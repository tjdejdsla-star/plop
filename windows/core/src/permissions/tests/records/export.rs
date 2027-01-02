//! 앱 조회, 파일 만들기, 실제 전송을 구별한다. 애플에 연결하거나 전송하지 않는다.
use super::*;
use crate::ship::review::Destination::*;

const EXPORT: &str = "xcodebuild -exportArchive -archivePath build/app.xcarchive -exportOptionsPlist build/export.plist -exportPath build/package -allowProvisioningUpdates > build/connect.log 2>&1";

#[test]
fn apple_review_app_lookup_does_not_say_upload() {
    for cmd in [
        "xcrun altool --list-apps --filter app.example.preview --output-format json 2>&1 | python3 -B -c 'print(1)'",
        "altool --list-apps --output-format json",
    ] {
        let b = Work::new();
        let Verdict::Ask(id) = b.run(cmd, "basic") else { panic!("조회 질문이 없음") };
        let a = b.plop.store().ask(id).unwrap();
        let need = crate::turn::card::of(b.plop.store(), &a);
        assert_eq!(need["text"], "애플에 등록된 앱을 조회할까요?", "{need}");
        assert_ne!(need["release_review"], true);
    }
}

#[test]
fn apple_review_only_a_proven_local_export_skips_release_review() {
    let work = crate::result::files::tests::room();
    let dir = work.join("작업실/drafts");
    std::fs::create_dir(dir.join("build")).unwrap();
    let plist = dir.join("build/export.plist");
    let dest = |cmd: &str| crate::permissions::apple_upload("Bash", &json!({"command":cmd}), dir.to_str().unwrap());
    assert_eq!(dest(EXPORT), Some(Unverified));
    for (value, expected) in [
        (r#"{"method":"development","destination":"export"}"#, None),
        (r#"{"method":"app-store-connect","destination":"upload"}"#, Some(Connect)),
        (r#"{"method":"release-testing"}"#, None),
        (r#"{"method":"app-store-connect","destination":false}"#, Some(Unverified)),
        (r#"{}"#, Some(Unverified)),
    ] {
        std::fs::write(&plist, value).unwrap();
        assert_eq!(dest(EXPORT), expected, "{value}");
    }
    std::fs::write(&plist, r#"{"destination":"upload"}"#).unwrap();
    assert_eq!(dest(&format!("xcrun {EXPORT}")), Some(Connect));
    assert_eq!(dest(&format!("{EXPORT} && git push")), Some(Multiple));
    assert_eq!(dest(&EXPORT.replace("build/connect.log", "../other")), Some(Multiple));
    assert_eq!(dest(&EXPORT.replace("build/export.plist", "$OPTS")), Some(Unverified));
    assert_eq!(dest("xcrun altool --list-apps --upload-app"), Some(Connect));
    assert_eq!(dest("xcrun altool --upload-app > build/other.log"), Some(Multiple));
    assert_eq!(dest(&format!("{EXPORT} > build/extra.log")), Some(Multiple));
    if crate::os::media::HERE {
        let xml = r#"<?xml version="1.0" encoding="UTF-8"?><!DOCTYPE plist PUBLIC "-//Apple//DTD PLIST 1.0//EN" "http://www.apple.com/DTDs/PropertyList-1.0.dtd">
            <plist version="1.0"><dict><key>destination</key><string>upload</string><key>method</key><string>app-store-connect</string></dict></plist>"#;
        std::fs::write(&plist, xml).unwrap();
        assert_eq!(dest(EXPORT), Some(Connect));
    }
}

#[test]
fn apple_review_archive_waits_for_proof_at_every_level() {
    let work = crate::result::files::tests::room();
    let dir = work.join("작업실/drafts");
    std::fs::create_dir(dir.join("build")).unwrap();
    let path = dir.join("build/export.plist");
    std::fs::write(&path, r#"{"method":"app-store-connect","destination":"upload"}"#).unwrap();
    let cmd = format!("cd '{}' && {EXPORT}", dir.display());
    let image = dir.join("비교.png");
    image::RgbImage::new(160, 332).save(&image).unwrap();
    for level in ["basic", "manual", "auto", "super"] {
        let b = Work::new();
        let s = b.plop.store();
        for _ in 0..2 {
            let verdict = b.run(&cmd, level);
            let Verdict::Deny(msg) = verdict else { panic!("검토 전 중간 허용창 {level} {verdict:?}") };
            assert!(msg.contains("적어 두었"), "{level} {msg}");
            b.no_cards();
        }
        let report = json!({"show_files":[{"path":image,"caption":"버튼 소리와 진동 비교"}]});
        s.update_job(b.job,json!({"status":"done","report":report,"title":"버튼 소리·진동 딱 맞추기","summary":"앞선 요약","result_text":"요약: 새 시험판을 만들었어요.\n바뀐 것: 버튼 소리 세 가지에 진동을 맞췄어요. 소리와 진동을 따로 또는 함께 비교할 수 있어요."}));
        let j = s.job(b.job).unwrap();
        let fin = crate::store::Finish {
            text: Some("요약: 새 시험판을 만들었어요.\n올리기: TestFlight에 올리기 | 애플에 빌드 전송".into()),
            ..Default::default()
        };
        for _ in 0..2 {
            (crate::ship::PIECE.finished)(&b.plop.app, &j, &fin);
            crate::lastask::settle(&b.plop.app, b.job);
        }
        let asks = s.q("SELECT * FROM asks WHERE status='pending' AND job_id=?", [b.job]);
        assert_eq!(asks.len(), 1);
        let need = crate::turn::card::of(s, &asks[0]);
        assert_eq!(need["text"], "App Store Connect에 올릴까요?", "{level} {need}");
        assert_eq!(need["release_review"], true);
        assert_eq!(need["show"][0]["kind"], "image");
        assert!(need["line"].as_str().unwrap().starts_with("버튼 소리 세 가지"));
        assert_eq!(need["acts"][0]["call"]["body"]["after"], 5);
        assert_eq!(need["acts"][0]["call"]["body"]["seen"], true);
    }
}
