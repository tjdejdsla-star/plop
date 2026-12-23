//! 명령이 부르는 주소.
use super::*;
use crate::engines::own_app;
use axum::body::Bytes;
use axum::http::HeaderMap;
use std::net::SocketAddr;

fn ask(uri: &str) -> Rq {
    Rq::new("GET", uri, HeaderMap::new(), Bytes::new(), Peer::Local(SocketAddr::from(([127, 0, 0, 1], 1))))
}

fn job(app: &A, title: &str, status: &str) -> i64 {
    app.store.ins("INSERT INTO jobs(title,status,created) VALUES(?,?,?)", (title, status, now()))
}

#[test]
fn waiting_ends_when_a_person_is_needed_or_the_job_is_over() {
    let app = own_app();
    let id = job(&app, "물어볼 일", "running");
    assert_eq!(hold(&app, &ask("/jobs/1"), id), None, "묻지 않았으면 찾아보지도 않는다");
    assert_eq!(hold(&app, &ask("/jobs/1?wait=0&need=1"), id), None);
    app.store.ins("INSERT INTO asks(job_id,kind,title,status,blocking,created) VALUES(?,'command','npm install 을 돌려도 될까요?','pending',1,?)", (id, now()));
    let began = Instant::now();
    assert_eq!(hold(&app, &ask("/jobs/1?wait=60"), id).unwrap()["text"], "npm install 을 돌려도 될까요?");
    app.store.x("UPDATE jobs SET status='done' WHERE id=?", [id]);
    assert_eq!(hold(&app, &ask("/jobs/1?wait=60"), id), None);
    assert!(began.elapsed() < Duration::from_secs(5));
}

#[test]
fn a_folder_leads_to_the_thread_that_worked_there() {
    let app = own_app();
    let root = crate::engines::test_room("where");
    let (shop, other) = (root.join("shop"), root.join("other"));
    std::fs::create_dir_all(shop.join("src")).unwrap();
    std::fs::create_dir_all(&other).unwrap();
    let id = job(&app, "문구 고치기", "done");
    app.store.set(&format!("folder:job:{id}"), json!({"path": shop.to_string_lossy()}));
    let thread = app.store.ins("INSERT INTO threads(project,title,state,created) VALUES('가게','첫 화면','open',?)", [now()]);
    app.store.x("INSERT INTO thread_items(kind,ref,thread,at) VALUES('job',?,?,?)", (id, thread, now()));
    let found = of_folder(&app, &shop.join("src")).unwrap();
    assert_eq!((int(&found["thread"]), st(&found["project"])), (thread, "가게"));
    assert_eq!(of_folder(&app, &other), None);
    std::fs::remove_dir_all(root).unwrap();
}

#[test]
fn the_command_file_must_be_there_to_be_turned_on() {
    let none = Path::new("/없는/bin/plop");
    let s = state(none);
    assert_eq!((&s["installed"], st(&s["hint"])), (&json!(false), MISSING));
}
