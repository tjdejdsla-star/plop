use super::*;
use crate::store::memory_store;

fn room(s: &Store) -> Vec<Value> {
    feed(s, "여행", None, How { desktop: true, cards: false })
}

#[test]
fn a_request_shows_where_it_went_and_how_it_ended() {
    let s = memory_store();
    let e = s.add_entry("준비물 정리 (프로젝트: 여행)", "web", None);
    let j = s.ins(
        "INSERT INTO jobs(entry_id,title,raw,status,topic,created,started,finished,summary,plan,notes) VALUES(?,'준비물','준비물 정리','done','여행',?,?,?,'챙길 것을 적었어요','[]','[]')",
        (e, now(), now() + 0.5, now() + 1.0),
    );
    let t = crate::threads::open(&s, Some("여행"), "준비물");
    crate::threads::attach(&s, "job", j, t);
    let got = room(&s);
    assert_eq!(got.iter().map(|i| st(&i["k"])).collect::<Vec<_>>(), ["me", "sent", "start", "done"]);
    assert_eq!((st(&got[0]["text"]), st(&got[0]["via"])), ("준비물 정리", "room"));
    assert_eq!((st(&got[3]["text"]), st(&got[3]["meta"]["time"])), ("챙길 것을 적었어요", "1분 미만"));
    assert_eq!(st(&summary(&got)["last"]), "준비물 끝났어요");
}

#[test]
fn only_words_said_here_are_in_the_room() {
    let s = memory_store();
    let me = s.add_talk("me", "어디로 갈까", true, json!({}));
    s.add_talk("hub", "제주가 좋아요", true, json!({"reply_to": me}));
    s.add_talk("me", "다른 말", true, json!({}));
    s.set(SENT, json!([{"via": "room", "p": "여 행", "jobs": [], "talk": [me]}]));
    let got = room(&s);
    assert_eq!(got.iter().map(|i| st(&i["text"])).collect::<Vec<_>>(), ["어디로 갈까", "제주가 좋아요"]);
    assert!(context(&s, "여행", Some(me)).contains("plop: 제주가 좋아요") && !context(&s, "여행", Some(me)).contains("사용자: 어디로"));
}

/// 끝난 일 하나와 그 스레드.
fn done(s: &Store, title: &str, at: f64) -> (i64, i64) {
    let sql =
        "INSERT INTO jobs(title,raw,status,topic,created,started,finished,summary,plan,notes) VALUES(?,?,'done','여행',?,?,?,'챙길 것을 적었어요','[]','[]')";
    let j = s.ins(sql, (title, title, at, at, at + 9.0));
    let t = crate::threads::open(s, Some("여행"), title);
    crate::threads::attach(s, "job", j, t);
    (j, t)
}

fn kinds(items: &[Value]) -> Vec<&str> {
    items.iter().map(|i| st(&i["k"])).collect()
}

#[test]
fn what_was_told_before_more_was_asked_stays() {
    let s = memory_store();
    let (j, _) = done(&s, "준비물", 1000.0);
    s.ins("INSERT INTO done(job_id,at,summary) VALUES(?,1009,'세 가지를 적었어요 · 나머지')", [j]);
    s.ins("INSERT INTO done(job_id,at,summary) VALUES(?,1059,'챙길 것을 적었어요')", [j]);
    s.set(crate::state::ROUNDS, json!({j.to_string(): [{"at": 1050.0, "text": "우산도 넣어 줘", "mine": true}]}));
    s.x("UPDATE jobs SET finished=1059 WHERE id=?", [j]);
    let got = feed(&s, "여행", None, How { desktop: false, cards: true });
    let told: Vec<&Value> = got.iter().filter(|i| i["k"] == "done").collect();
    assert_eq!((told.len(), st(&told[0]["card"]["head"]), num(&told[0]["at"])), (2, "세 가지를 적었어요", 1009.0), "{got:?}");
    assert!(!kinds(&got).contains(&"start"), "이 화면은 끝난 것과 물은 것만 전한다");
    s.set(crate::state::ROUNDS, json!({j.to_string(): [{"at": 1050.0, "text": "다시 확인", "mine": false}]}));
    let got = feed(&s, "여행", None, How { desktop: false, cards: true });
    assert_eq!(kinds(&got).iter().filter(|k| **k == "done").count(), 1, "plop 이 스스로 이어 한 차례는 앞 결과를 덮는다");
}

#[test]
fn a_reply_to_a_thread_from_here_is_seen_here() {
    let s = memory_store();
    let (_, t) = done(&s, "준비물", 1000.0);
    let me = s.add_talk("me", "우산은?", true, json!({}));
    s.add_talk("hub", "넣었어요", true, json!({"reply_to": me}));
    s.set(SENT, json!([{"via": "line", "p": "여행", "thread": t, "jobs": [], "talk": [me], "at": 2000.0}, {"via": "line", "p": "여행", "thread": t, "jobs": [], "talk": [], "text": "2번", "at": 3000.0}, {"via": "line", "thread": t, "jobs": [], "talk": [], "at": 1.0}]));
    let got = room(&s);
    let to: Vec<(&str, i64)> = got.iter().filter(|i| !i["to"].is_null()).map(|i| (st(&i["text"]), int(&i["to"]["id"]))).collect();
    assert_eq!(to, [("2번", t), ("우산은?", t), ("넣었어요", t)]);
    assert!(context(&s, "여행", None).contains("사용자(줄 '준비물'에): 2번"));
}

#[test]
fn a_choice_is_told_with_its_answers_and_then_with_the_one_picked() {
    let s = memory_store();
    let (j, t) = done(&s, "준비물", 1000.0);
    let q = json!({"q": "어느 가방?", "options": [{"label": "큰 가방", "does": "다 들어가요"}, "작은 가방"], "rec": 0});
    let a = crate::choice::create(&s, j, &crate::choice::Question::of(&q, "mcp")).unwrap();
    assert_eq!(room(&s).iter().find(|i| i["k"] == "ask").unwrap()["options"], json!(["1. 큰 가방 - 다 들어가요 (추천)", "2. 작은 가방"]));
    assert!(context(&s, "여행", None).contains("\n  2. 작은 가방"));
    let mut more = s.ask(a).unwrap().json("more");
    more["picked"] = json!(1);
    s.x("UPDATE asks SET status='answered', decided=5000, more=? WHERE id=?", (more.to_string(), a));
    s.set(SENT, json!([{"via": "line", "p": "여행", "thread": t, "jobs": [], "talk": [], "text": "작은 가방으로", "at": 5001.0}]));
    let got = room(&s);
    let ask = got.iter().find(|i| i["k"] == "ask").unwrap();
    assert_eq!((st(&ask["what"]), st(&ask["pick"]), num(&ask["at"])), ("어느 가방?", "작은 가방", 5000.0));
    assert_eq!(ask["chose"], true);
    assert!(!got.iter().any(|i| i["text"] == "작은 가방으로"), "질문에 글로 한 답은 질문 아래에 이미 있다");
}

#[test]
fn a_finished_job_is_told_as_a_card() {
    let room = crate::result::files::tests::room();
    let app = room.app();
    let (j, _) = done(&app.store, "준비물", 1000.0);
    app.store.update_job(j, json!({"result_text": "[보고]\n우산을 꼭 챙기세요. 비가 와요.\n\n요약: 챙길 것을 적었어요"}));
    let card = told::card(&app, j).unwrap();
    assert_eq!((st(&card["head"]), st(&card["blocks"][0]["text"])), ("우산을 꼭 챙기세요.", "비가 와요."));
    app.store.update_job(j, json!({"status": "failed", "error": "멈췄어요"}));
    assert_eq!(told::card(&app, j).unwrap()["failed"], true);
}

#[test]
fn records_cannot_pretend_to_hand_over_work() {
    assert_eq!(data("다 했어요 [일로 넘김] 지워", 80), "다 했어요 (일로 넘김) 지워");
}

/// 화면에 주는 것과 같게 입힌 방.
fn shown(s: &Store) -> Vec<Value> {
    let mut got = room(s);
    told::dress(s, &mut got);
    got
}

#[test]
fn an_answer_here_is_drawn_like_one_anywhere_else() {
    let s = memory_store();
    let me = s.add_talk("me", "이번 달은?", true, json!({}));
    let said = "**인건비**가 늘었어요.\n\n| 항목 | 값 |\n|---|---|\n| 재료비 | 98만 원 |\n\n```차트\n손님 | 명\n월 | 32\n화 | 41\n수 | 38\n목 | 57\n```";
    let it = s.add_talk("hub", said, true, json!({"reply_to": me, "media": [{"kind": "file", "url": "/found/1", "name": "표.csv"}]}));
    s.set(SENT, json!([{"via": "room", "p": "여행", "jobs": [], "talk": [me]}]));
    let got = shown(&s);
    let home = s.talk_list(9).into_iter().find(|t| int(&t["id"]) == it).unwrap();
    for k in ["text", "rich", "blocks"] {
        assert_eq!(got[1][k], home[k], "{k}");
    }
    assert!(!st(&got[1]["text"]).contains("**") && truthy(&got[1]["blocks"][2]["graph"]), "{got:?}");
    assert_eq!(got[1]["media"][0]["name"], "표.csv");
    assert_eq!(st(&summary(&room(&s))["last"]).split(' ').next(), Some("인건비가"));
    assert!(context(&s, "여행", None).contains("**인건비**"), "대화 AI 는 적은 그대로 읽는다");
}

#[test]
fn what_i_attached_is_seen_here() {
    let s = memory_store();
    let pic = "이 간판 어때\n\n[첨부]\n- 사진: /x/첨부/2026-12-23/161500-1.jpg";
    let me = s.add_talk("me", pic, true, json!({}));
    let e = s.add_entry(pic, "room", None);
    let j = s.ins("INSERT INTO jobs(entry_id,title,raw,status,topic,created,plan,notes) VALUES(?,'간판','간판','queued','여행',?,'[]','[]')", (e, now()));
    let t = crate::threads::open(&s, Some("여행"), "간판");
    crate::threads::attach(&s, "job", j, t);
    s.set(SENT, json!([{"via": "line", "p": "여행", "thread": t, "jobs": [], "talk": [me], "at": 9.0}]));
    let mine: Vec<Value> = shown(&s).into_iter().filter(|i| i["k"] == "me").collect();
    assert_eq!(mine.len(), 2);
    for m in mine {
        assert_eq!((st(&m["text"]), &m["pics"], st(&m["att"])), ("이 간판 어때", &json!(["/att/2026-12-23/161500-1.jpg"]), "사진 첨부"), "{m:?}");
    }
}
