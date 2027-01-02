//! 같은 허락을 받아도 진행할 수 없는 올리기와 설치. 현재 차례에 남은 사유만 본다.
use crate::result::lines;
use crate::threads::text::key;

fn has(s: &str, words: &[&str]) -> bool {
    words.iter().any(|w| s.contains(w))
}

pub(crate) fn waiting_for(task: &str, why: &str) -> bool {
    let task = key(task);
    let why = key(why);
    let phone = has(&task, &["아이폰", "iphone", "실기기", "실제기기", "기기설치", "휴대폰", "안드로이드", "android", "태블릿", "ipad", "아이패드"]);
    let upload = has(&task, &["appstore", "앱스토어", "testflight", "테스트플라이트", "시험판배포", "업로드", "올리기", "배포"]);
    // 시뮬레이터, 빌드, 기기 연결 여부를 다루는 화면 자체의 오류는 고칠 수 있다.
    if !phone && !upload
        || has(
            &why,
            &[
                "시뮬레이터에서",
                "연결되지않아도",
                "연결되지않을때",
                "로그인화면",
                "빌드실패",
                "컴파일오류",
                "앱이종료",
                "충돌해",
                "겹쳐",
                "코드오류",
                "서명오류",
                "크래시",
            ],
        )
    {
        return false;
    }
    if upload
        && (has(&why, &["appstoreconnect", "앱스토어커넥트", "애플에", "애플의", "애플에서", "애플개발자", "testflight", "테스트플라이트"])
            && has(
                &why,
                &[
                    "앱등록이필요",
                    "최종등록이남",
                    "앱등록이남",
                    "앱등록을마쳐",
                    "앱등록을완료해야",
                    "생성버튼을직접",
                    "앱을등록해야",
                    "신규앱등록",
                    "앱등록이없",
                    "앱등록을먼저",
                    "앱을먼저등록",
                    "앱항목이없",
                    "앱이등록되지않",
                    "등록된앱이없",
                    "앱기록이없",
                    "앱레코드가없",
                    "앱미등록",
                    "로그인이필요",
                    "로그인해야",
                    "계정인증이필요",
                    "배포권한이없",
                ],
            )
            || why.contains("apprecord") && why.contains("notfoundonappstoreconnect"))
    {
        return true;
    }
    // TestFlight 전송 자체에는 휴대폰 연결이 필요하지 않다.
    let remote_only =
        has(&task, &["appstoreconnect", "앱스토어커넥트", "testflight", "테스트플라이트"]) && !has(&task, &["실기기", "직접눌러", "실제기기", "연결된아이폰"]);
    phone
        && !remote_only
        && (has(&why, &["devicenotcurrentlyreachable", "deviceisnotcurrentlyreachable", "coredeviceerror1011", "deviceislocked", "nodevices/emulatorsfound"])
            || has(&why, &["아이폰", "iphone", "휴대폰", "기기", "단말", "ipad", "아이패드"])
                && has(
                    &why,
                    &[
                        "연결되지않",
                        "연결되어있지않",
                        "연결돼있지않",
                        "연결이안",
                        "기기에연결할수없",
                        "아이폰에연결할수없",
                        "미연결",
                        "연결대기",
                        "기기연결이필요",
                        "기기가없",
                        "기기를찾을수없",
                        "잠겨있",
                        "잠금해제가필요",
                        "잠금을풀어",
                    ],
                ))
}

/// 검토도 설치가 이뤄지지 않았다고 확인했을 때만 작업자의 미완료 사유를 함께 본다.
pub(crate) fn blocked_check(what: &str, how: &str, missed: &str) -> bool {
    if waiting_for(what, how) {
        return true;
    }
    !missed.is_empty()
        && has(
            &key(how),
            &["설치하지못", "설치되지않", "설치하지않", "설치여부를확인할수없", "올리지못", "업로드되지않", "업로드하지못", "배포되지않", "실기기미확인"],
        )
        && waiting_for(what, &format!("{how} {missed}"))
}

pub(crate) fn unmet(text: &str, what: &str) -> bool {
    lines::all(text, r"못\s*한\s*것").last().is_some_and(|why| waiting_for(what, why))
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn a_missing_external_step_is_scoped_to_its_destination() {
        for (task, why) in [
            ("아이폰 설치", "아이폰 연결 대기"),
            ("iPhone에 설치", "This device is not currently reachable"),
            ("기기 설치", "CoreDeviceError 1011"),
            ("안드로이드 휴대폰", "no devices/emulators found"),
            ("TestFlight 업로드", "App record with bundle identifier not found on App Store Connect"),
            ("앱스토어 올리기", "App Store Connect에 로그인이 필요해요"),
            ("아이폰에서 확인", "기기가 잠겨 있어요"),
            ("TestFlight에 올리기", "애플의 최종 등록이 남아 시험판 배포와 실제 아이폰 진동 확인을 마치지 못했어요."),
            ("App Store Connect에 올리기", "애플에서 앱 등록을 완료해야 해요."),
        ] {
            assert!(waiting_for(task, why), "{task} {why}");
        }
        for (task, why) in [
            ("웹 서버 반영", "아이폰이 연결되지 않았어요"),
            ("TestFlight로 보내기", "기기 연결 대기"),
            ("아이폰 앱을 TestFlight에 올리기", "아이폰이 연결되지 않았어요"),
            ("아이폰 시안", "아이폰이 연결되지 않아도 소리가 나야 해요"),
            ("아이폰 앱 빌드", "시뮬레이터에서 기기를 찾을 수 없어요"),
            ("아이폰 설치", "아이폰에서 로그인이 필요해요"),
            ("올리기", "앱의 로그인 화면에 글자가 겹쳐요"),
            ("TestFlight에 올리기", "애플의 로그인 화면에 버튼이 겹쳐요."),
            ("웹에 반영하기", "애플의 최종 등록이 남았어요."),
        ] {
            assert!(!waiting_for(task, why), "{task} {why}");
        }
        assert!(!unmet("근거: 앱이 등록되지 않아 실패했지만 다시 성공했어요.\n못 한 것: 없음", "TestFlight"));
    }
}
