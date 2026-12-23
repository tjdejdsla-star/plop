//! 하루 정리: 처음 한 번만 만들고, 빈 날은 보내지 않고, 말로 때를 바꾼다.
use super::*;
use crate::store::{memory_store, Finish, NewJob};

struct Bench {
    app: A,
    _rt: tokio::runtime::Runtime,
}

fn bench() -> Bench {
    let rt = tokio::runtime::Builder::new_multi_thread().worker_threads(1).enable_all().build().unwrap();
    let app = App::with(rt.handle().clone(), memory_store());
    row::table(&app.store);
    Bench { app, _rt: rt }
}

#[test]
fn the_row_is_made_once_and_stays_deleted() {
    let b = bench();
    let s = &b.app.store;
    start(&b.app);
    let row = booked(s).unwrap();
    assert_eq!((row.rule.at.as_deref(), row.status.as_str()), (Some("21:00"), "on"));
    row::set_status(s, &row, "cancelled", None);
    start(&b.app);
    assert!(booked(s).is_none());
}

#[test]
fn words_turn_it_off_and_move_it() {
    let b = bench();
    start(&b.app);
    let say = |t: &str| command(&b.app, t);
    assert_eq!(say("하루 정리 꺼 줘").unwrap(), "하루 정리를 보내지 않을게요. \"하루 정리 켜 줘\"라고 하면 다시 보내요.");
    assert_eq!(booked(&b.app.store).unwrap().status, "paused");
    say("하루 정리 저녁 8시로 바꿔 줘").unwrap();
    let row = booked(&b.app.store).unwrap();
    assert_eq!((row.rule.at.as_deref(), row.status.as_str()), (Some("20:00"), "on"));
    assert!(say("하루 정리 언젠가로 바꿔 줘").unwrap().contains("알아듣지 못했어요"));
    assert!(say("하루 정리하는 법 알려 줘").is_none());
}

#[test]
fn an_empty_day_sends_nothing_and_a_full_one_sends_a_card() {
    let b = bench();
    let s = &b.app.store;
    assert_eq!(send(&b.app).0, "오늘은 알릴 것이 없어 보내지 않음");
    let id = s.add_job(NewJob { raw: "표지".into(), title: "표지 <b>만들기".into(), status: "running".into(), ..Default::default() });
    s.finish_job(id, Finish { summary: Some("다 했어요".into()), ..Default::default() });
    let d = Digest::build(&b.app, now());
    assert_eq!((d.done.len(), d.empty()), (1, false));
    assert!(d.text().contains("끝난 일 1개\n- "));
    assert!(page::page(&d).contains("표지 &lt;b&gt;만들기"));
    assert_eq!(d.card()["stats"][0], json!({"label": "끝난 일", "value": "1"}));
}
