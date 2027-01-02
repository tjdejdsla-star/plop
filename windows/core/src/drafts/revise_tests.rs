//! 카드에서 고르지 않고 말로 고쳐 달라고 하면 앞 시안이 내 차례에서 내려가고, 새 시안만 뜬다.
use super::tests::{call, end, job, write};
use super::*;
use crate::result::files::tests::{room, Room};
use crate::threads::{self, inbox};
use crate::work::{self, Once};

/// 스레드에 놓인 시안 둘을 낸 일.
fn start(app: &A, work: &Room) -> i64 {
    let id = job(app, work);
    threads::place(&app.store, id, &json!({}));
    id
}

fn say(app: &A, id: i64, text: &str) {
    assert!(work::follow(app, &app.store.job(id).unwrap(), text, &Once::default()));
}

/// 내 차례 카드에 뜬 시안의 글자와, 열려 있는 '시안 고르기' 줄의 수.
fn waiting(app: &A) -> (Vec<String>, usize) {
    let keys = |m: &Value| m["need"]["picks"].as_array().into_iter().flatten().map(|p| st(&p["id"]).to_string()).collect::<Vec<_>>();
    let cards = inbox::brief(&app.store).me.iter().flat_map(keys).collect();
    (cards, app.store.q("SELECT id FROM mine WHERE title=? AND status='open'", [PICK_TITLE]).len())
}

fn keys(list: &[&str]) -> Vec<String> {
    list.iter().map(|k| k.to_string()).collect()
}

fn run(app: &A, id: i64, text: &str) {
    app.store.update_job(id, json!({"status": "running"}));
    end(app, id, text);
}

fn opens(app: &A, id: i64, key: &str, name: &str) -> bool {
    let rq = Rq::new("GET", &format!("/jobs/{id}/draft/{key}"), Default::default(), Default::default(), crate::http::Peer::Phone("t".into()));
    matches!(crate::http::handle(app, rq), Reply::File(f) if f.path.ends_with(name))
}

#[test]
fn asking_for_changes_in_words_takes_the_old_drafts_down_and_only_the_new_ones_come_up() {
    let work = room();
    let app = work.app();
    let id = start(&app, &work);
    assert_eq!(waiting(&app), (keys(&["A", "B"]), 1));

    say(&app, id, "1번으로 하되 더 다듬자");
    assert_eq!(waiting(&app), (vec![], 0), "말한 때부터 내려간다");
    let note = guide(&app.store, &app.store.job(id).unwrap(), true);
    assert!(note.contains("앞 시안(A, B)") && note.contains("글자는 C, D, E 를") && !note.contains("{keys}"), "{note}");
    app.store.update_job(id, json!({"status": "running"}));
    assert_eq!(waiting(&app), (vec![], 0), "하는 동안에도 뜨지 않는다");

    let (c, d) = (write(&work, "플롭-1-시안C-둥근.html"), write(&work, "플롭-1-시안D-네모.html"));
    end(&app, id, &format!("시안: C | 둥근 | 둥글다 | {c}\n시안: D | 네모 | 각지다 | {d}\n요약: 다듬었어요\n파일: {c}"));
    assert_eq!(waiting(&app), (keys(&["C", "D"]), 1), "새 시안만 뜬다");
    assert!(opens(&app, id, "A", "플롭-1-시안A-굵은.html") && opens(&app, id, "B", "플롭-1-시안B-가는.html"), "앞 시안도 열린다");
    assert!(call(&app, id, json!({"key": "D"})).is_ok());
}

#[test]
fn narrowing_to_one_result_does_not_bring_the_old_drafts_back() {
    let work = room();
    let app = work.app();
    let id = start(&app, &work);
    say(&app, id, "1번으로 하되 더 다듬자");
    let last = write(&work, "플롭-1-다듬은.html");
    run(&app, id, &format!("요약: 다듬었어요\n파일: {last}"));
    assert_eq!(waiting(&app), (vec![], 0));
    assert!(opens(&app, id, "A", "플롭-1-시안A-굵은.html"));
}

#[test]
fn the_old_drafts_come_back_when_nothing_new_was_made_or_the_words_were_withdrawn() {
    let work = room();
    let app = work.app();
    let id = start(&app, &work);
    say(&app, id, "두 안이 어떻게 다른지 알려 줘");
    run(&app, id, "요약: 글씨 굵기가 달라요\n파일: 없음");
    assert_eq!(waiting(&app), (keys(&["A", "B"]), 1), "답만 했으면 다시 고를 수 있다");
    say(&app, id, "제목을 더 크게 해 줘");
    assert_eq!(waiting(&app), (vec![], 0));
    assert!(work::cancel(&app, id));
    assert_eq!(waiting(&app), (keys(&["A", "B"]), 1), "시킨 말을 거두면 앞 시안으로 돌아간다");
}

#[test]
fn drafts_already_passed_over_do_not_come_back() {
    let work = room();
    let app = work.app();
    let id = start(&app, &work);
    call(&app, id, json!({"skip": true})).unwrap();
    assert_eq!(waiting(&app), (vec![], 0));
    say(&app, id, "글씨 굵기를 알려 줘");
    assert!(work::cancel(&app, id));
    assert_eq!(waiting(&app), (vec![], 0));
    say(&app, id, "글씨 굵기를 알려 줘");
    run(&app, id, "요약: 700이에요\n파일: 없음");
    assert_eq!(waiting(&app), (vec![], 0));
}

#[test]
fn what_plop_goes_on_with_by_itself_only_hides_the_drafts_for_a_while() {
    let work = room();
    let app = work.app();
    let id = start(&app, &work);
    assert!(work::carry_on(&app, &app.store.job(id).unwrap(), "[각자 자리] 합치다 겹쳤다", "마저 합치기"));
    assert_eq!(waiting(&app).0, keys(&[]));
    run(&app, id, "요약: 합쳤어요");
    assert_eq!(waiting(&app), (keys(&["A", "B"]), 1));
}

#[test]
fn a_new_job_that_takes_the_words_over_passes_the_old_drafts() {
    let work = room();
    let app = work.app();
    let id = start(&app, &work);
    passed(&app.store, id);
    assert_eq!(waiting(&app), (vec![], 0));
    assert!(opens(&app, id, "A", "플롭-1-시안A-굵은.html"));
    call(&app, id, json!({"skip": false})).unwrap();
    assert_eq!(waiting(&app), (keys(&["A", "B"]), 1), "다시 고를 수 있다");

    // 고치는 동안 새 일이 이어받으면, 하던 것이 멈춘 뒤에도 되살아나지 않는다
    say(&app, id, "제목을 더 크게 해 줘");
    app.store.update_job(id, json!({"status": "running"}));
    passed(&app.store, id);
    app.store.update_job(id, json!({"status": "done", "finished": now()}));
    undone(&app.store, id);
    assert_eq!(waiting(&app), (vec![], 0));
    call(&app, id, json!({"skip": false})).unwrap();
    assert_eq!(waiting(&app), (keys(&["A", "B"]), 1));
}

/// 새 시안의 줄. 글자마다 새 파일이다.
fn lines(work: &Room, keys: &[&str], more: &str) -> String {
    keys.iter().map(|k| format!("시안: {k} | {k}안 | 새로 만든 것 | {}{more}\n", write(work, &format!("플롭-1-시안{k}-새것.html")))).collect()
}

const OLD: &str =
    "시안: A | 굵은 글씨 | 멀리서도 읽혀요 | 작업실/drafts/플롭-1-시안A-굵은.html\n시안: B | 가는 선 | 가늘다 | 작업실/drafts/플롭-1-시안B-가는.html\n";

#[test]
fn words_that_sound_like_one_result_still_bring_up_what_was_changed_or_added() {
    for (said, new) in [
        ("시안 하나 더 만들어 줘", &["C"][..]),
        ("하나만 더 보여 줘", &["C"]),
        ("다른 느낌으로 하나 더 추가해 줘", &["C"]),
        ("버튼 눌러 보니 색이 약해, 둘 다 더 진하게 고쳐 줘", &["C", "D"]),
        ("버튼 소리도 나게 둘 다 바꿔 줘", &["C", "D"]),
        ("시안 여섯 개 더 보여 줘", &["C", "D", "E", "F", "G", "H"]),
    ] {
        let work = room();
        let app = work.app();
        let id = start(&app, &work);
        say(&app, id, said);
        assert_eq!(waiting(&app), (vec![], 0), "{said}");
        let note = guide(&app.store, &app.store.job(id).unwrap(), true);
        let letters = ["C", "D", "E", "F", "G", "H"][..new.len().max(3)].join(", ");
        assert!(note.contains("[앞 시안을 고치는 차례]") && note.contains(&format!("{letters} 를 차례로")), "{said}: {note}");
        run(&app, id, &format!("{}요약: 만들었어요\n파일: 작업실/drafts/플롭-1-시안C-새것.html", lines(&work, new, "")));
        assert_eq!(waiting(&app), (keys(new), 1), "{said}");
        assert!(call(&app, id, json!({"key": new[new.len() - 1]})).is_ok(), "{said}");
    }
}

#[test]
fn an_older_card_cannot_choose_or_remake_the_next_round_with_the_same_letters() {
    let work = room();
    let app = work.app();
    let id = start(&app, &work);
    let first = inbox::brief(&app.store).me[0]["need"]["picks"][0]["call"]["body"].clone();
    assert_eq!(first, json!({"key":"A","round":1}));
    assert!(call(&app, id, json!({"again":true,"round":1,"note":"둘 다 다시 만들어 줘"})).is_ok());
    run(&app, id, &format!("{}요약: 다시 만들었어요\n파일: 작업실/drafts/플롭-1-시안A-새것.html", lines(&work, &["A", "B"], "")));
    // 만든 쪽이 A·B를 다시 써도 앞 시안을 덮지 않도록 C·D로 바꾼다.
    assert_eq!(waiting(&app), (keys(&["C", "D"]), 1));
    let next = inbox::brief(&app.store).me[0]["need"]["picks"][0]["call"]["body"].clone();
    assert_eq!(next, json!({"key":"C","round":2}));
    for stale in [
        first,
        json!({"key":"C","round":1}),
        json!({"again":true,"round":1}),
        json!({"key":"C","round":"2"}),
        json!({"key":"D","round":null}),
    ] {
        assert_eq!(call(&app, id, stale), Err((409, "시안이 바뀌었어요. 새 시안을 확인해 주세요.".into())));
        assert_eq!(waiting(&app), (keys(&["C", "D"]), 1));
    }
    assert!(call(&app, id, next).is_ok());
}

#[test]
fn a_single_new_draft_comes_with_its_picture_and_one_button() {
    let work = room();
    let app = work.app();
    let id = start(&app, &work);
    say(&app, id, "다른 느낌으로 하나 더 추가해 줘");
    let c = write(&work, "플롭-1-시안C-둥근.html");
    run(&app, id, &format!("시안: C | 둥근 | 둥글다 | {c}\n요약: 하나 더 만들었어요\n파일: {c}"));
    let card = inbox::brief(&app.store).me[0]["need"].clone();
    assert_eq!((st(&card["text"]), st(&card["line"])), ("이 시안이 마음에 들면 골라 주세요", "둥근 · 둥글다"));
    assert_eq!(card["acts"], json!([{"id": "C", "label": "이걸로 하기", "call": {"path": format!("/jobs/{id}/pick"), "body": {"key": "C", "round": 2}}}]));
    assert_eq!(card["show"][0]["url"], format!("/jobs/{id}/draft/C"));

    call(&app, id, json!({"skip": true})).unwrap();
    assert_eq!(waiting(&app), (vec![], 0));
    call(&app, id, json!({"skip": false, "round": 2, "shown": ["C"]})).unwrap();
    assert_eq!(waiting(&app), (keys(&["C"]), 1), "하나뿐이어도 다시 고를 수 있다");
    assert!(call(&app, id, json!({"key": "C"})).is_ok());
    assert_eq!(waiting(&app), (vec![], 0));
    assert!(opens(&app, id, "A", "플롭-1-시안A-굵은.html") && opens(&app, id, "B", "플롭-1-시안B-가는.html"));
}

#[test]
fn old_drafts_written_again_in_the_answer_stay_out_of_the_new_choice() {
    let work = room();
    let app = work.app();
    let id = start(&app, &work);
    say(&app, id, "하나만 더 보여 줘");
    run(&app, id, &format!("{OLD}{}요약: 하나 더 만들었어요\n파일: 작업실/drafts/플롭-1-시안A-굵은.html", lines(&work, &["C"], "")));
    assert_eq!(waiting(&app), (keys(&["C"]), 1));

    // 앞 글자를 다시 쓴 새 파일은 안 쓴 글자를 받는다
    say(&app, id, "A안 제목을 더 크게 고쳐 줘");
    let again = write(&work, "플롭-1-시안A-큰제목.html");
    run(&app, id, &format!("시안: A | A안 | 제목을 키웠다 | {again}\n요약: 키웠어요\n파일: {again}"));
    assert_eq!(waiting(&app), (keys(&["D"]), 1));
    assert_eq!(inbox::brief(&app.store).me[0]["need"]["line"], "D안 · 제목을 키웠다");
    assert!(opens(&app, id, "A", "플롭-1-시안A-굵은.html") && opens(&app, id, "D", "플롭-1-시안A-큰제목.html"));
}

#[test]
fn an_answer_that_only_names_the_old_drafts_lets_them_be_picked_again() {
    let work = room();
    let app = work.app();
    let id = start(&app, &work);
    let shown = |app: &A| {
        let mut card = Map::new();
        attach(&app.store, &app.store.job(id).unwrap(), &mut card, &mut vec![]);
        card.get("drafts").map_or(0, |d| d["items"].as_array().unwrap().len())
    };
    let other = write(&work, "안내문.md");
    for (said, file) in [("둘 가운데 뭐가 더 잘 읽혀?", "없음"), ("A안이 더 낫나?", "작업실/drafts/플롭-1-시안A-굵은.html"), ("안내문도 하나 써 줘", &other)]
    {
        say(&app, id, said);
        assert_eq!(waiting(&app), (vec![], 0), "{said}");
        run(&app, id, &format!("{OLD}요약: 답했어요\n파일: {file}"));
        assert_eq!((waiting(&app), shown(&app)), ((keys(&["A", "B"]), 1), 2), "{said}");
    }
    assert!(call(&app, id, json!({"key": "B"})).is_ok());
}

#[test]
fn a_word_that_settles_on_one_ends_without_another_choice() {
    let work = room();
    let app = work.app();
    let id = start(&app, &work);
    say(&app, id, "굵은 글씨 하나만 남겨 줘");
    assert_eq!(guide(&app.store, &app.store.job(id).unwrap(), true), "");
    run(&app, id, &format!("{OLD}요약: 하나로 마무리했어요\n파일: 작업실/drafts/플롭-1-시안A-굵은.html"));
    assert_eq!(waiting(&app), (vec![], 0));
}

#[test]
fn only_the_topic_that_was_talked_about_is_asked_again() {
    let work = room();
    let app = work.app();
    let id = app
        .store
        .add_job(crate::store::NewJob { title: "화면".into(), raw: "화면 시안 두 개씩".into(), status: "running".into(), ..Default::default() });
    threads::place(&app.store, id, &json!({}));
    let first = [(["A", "B"], "잠금 화면"), (["C", "D"], "모아보기"), (["E", "F"], "카드")].map(|(k, g)| lines(&work, &k, &format!(" | 주제={g}"))).concat();
    end(&app, id, &format!("{first}요약: 만들었어요\n파일: 없음"));
    call(&app, id, json!({"key": "A"})).unwrap();
    assert_eq!(waiting(&app).0, keys(&["C", "D"]));

    say(&app, id, "이건 어떻게 다른 거야?");
    run(&app, id, "요약: 색이 달라요\n파일: 없음");
    assert_eq!(waiting(&app).0, keys(&["C", "D"]), "이미 고른 주제는 다시 묻지 않는다");

    say(&app, id, "둘 다 더 진하게 고쳐 줘");
    assert!(guide(&app.store, &app.store.job(id).unwrap(), true).contains("손대지 않은 주제는"));
    run(&app, id, &format!("{}{}요약: 진하게 했어요\n파일: 없음", lines(&work, &["G"], " | 주제=모아 보기"), lines(&work, &["H"], "")));
    assert_eq!(waiting(&app).0, keys(&["G", "H"]), "말한 주제는 새 시안만 뜬다");
    call(&app, id, json!({"key": "G"})).unwrap();
    assert_eq!(waiting(&app).0, keys(&["E", "F"]), "말하지 않은 주제는 그대로 남는다");
    call(&app, id, json!({"key": "F"})).unwrap();
    let said = app.store.job(id).unwrap().s("followup").to_string();
    assert!(["잠금 화면 · A안", "모아보기 · G안", "카드 · F안"].iter().all(|w| said.contains(w)), "{said}");
}
