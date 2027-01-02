//! 옮겨 오기의 약속: 옛 폴더는 한 글자도 바뀌지 않고, 잃은 것과 두고 온 것은 모두 말하고, 스스로 도는 것은 없고, 몇 번을 해도 같다.
use super::sample::{print, OldPlop, DAY};
use super::*;
use crate::temp;
use crate::testing::{without_english, Plop};
use crate::{connectors, guard};
use std::fs;
use std::path::{Path, PathBuf};

/// 빈 새 자료 폴더의 기록.
fn new_plop() -> Store {
    temp::data("moving");
    Store::open(&conf::data().join("plop.db"), Arc::default()).unwrap()
}

fn ask(old: &OldPlop) -> Ask {
    Ask { from: old.from(), ..Ask::default() }
}

fn moved(old: &OldPlop, s: &Store) -> Report {
    records(s, &ask(old)).unwrap_or_else(|e| panic!("{}", e.msg))
}

fn count(s: &Store, sql: &str) -> i64 {
    s.one(sql, []).unwrap().i("n")
}

/// 보고에서 그 이름의 줄.
fn line<'a>(list: &'a [Line], what: &str) -> &'a Line {
    list.iter().find(|l| l.what == what).unwrap_or_else(|| panic!("{what} 줄이 없다: {:?}", list.iter().map(|l| &l.what).collect::<Vec<_>>()))
}

/// 바꾸기 앞에 있던 것을 남긴 폴더.
fn shelved() -> PathBuf {
    let all = fs::read_dir(conf::data().join("backups")).unwrap().flatten();
    all.map(|e| e.path()).find(|p| p.to_string_lossy().contains("옮기기앞")).unwrap()
}

fn sorted(names: &[String]) -> Vec<&str> {
    let mut all: Vec<&str> = names.iter().map(String::as_str).collect();
    all.sort_unstable();
    all
}

#[test]
fn everything_the_new_plop_can_show_comes_over_as_it_was() {
    let (s, old) = (new_plop(), OldPlop::full());
    let r = moved(&old, &s);
    // 손대지 않는 표는 줄과 칸이 하나도 다르지 않다
    let from = Old::open(old.dir.clone()).unwrap();
    for t in tables::names().filter(|t| !["jobs", "asks", "talk", "msgs", "sched", "memos"].contains(t)) {
        let mut were = vec![];
        let read = |r: Row| {
            were.push(r.0);
            Ok(())
        };
        from.rows(t, read).unwrap();
        let here = s.q(&format!("SELECT * FROM {t} ORDER BY rowid"), []);
        assert!(!here.is_empty() && were.len() == here.len(), "{t}");
        for (was, now) in were.iter().zip(&here) {
            was.iter().for_each(|(k, v)| assert_eq!(v, now.v(k), "{t}.{k}"));
        }
    }
    let n = |what: &str| line(&r.brought, what).n;
    assert_eq!([n("프로젝트"), n("스레드"), n("맡긴 일"), n("대화"), n("메모"), n("내가 할 일"), n("예약")], [2, 4, 9, 4, 5, 1, 3]);
    assert_eq!([n("기억 파일"), n("내 기능의 파일"), n("하루 정리"), n("한 번 허용해 기억한 것")], [2, 2, 1, 2]);
    assert_eq!([1, 8].map(|id| s.job(id).unwrap().s("report").to_string()), [r#"{"head":"됐어요"}"#, r#"{"head":"바꿨어요. 앱에 들어갔어요."}"#]);
    assert_eq!(s.job(8).unwrap().s("summary"), "바꿨어요. 앱에 들어갔어요.", "목록의 한 줄도 같은 말을 한다");
    assert_eq!(s.get("me")["about"], "동네 빵집을 해요");
    assert_eq!(fs::read_to_string(conf::data().join("memory/projects/빵집.md")).unwrap(), "주문은 전날 밤까지 받아요.");
    assert_eq!((r.until, r.hurt.len()), (DAY + 500.0, 0));
    assert!(!r.restart && r.next == ["새 plop 을 켜 주세요."], "{:?}", r.next);
}

#[test]
fn a_place_only_a_part_of_the_work_used_moves_to_the_whole_work() {
    let (s, old) = (new_plop(), OldPlop::full());
    old.put("jobs", json!({"id": 40, "title": "달력 넣기", "status": "done", "created": DAY, "kind": "project"}));
    for (id, state) in [(41, "dropped"), (42, "merged")] {
        old.put("jobs", json!({"id": id, "title": "화면", "status": "done", "created": DAY, "kind": "mission", "parent": 40}));
        old.file(&format!("site/{id}.json"), format!(r#"{{"job": {id}, "sites": [{{"state": "{state}", "branch": "plop-{id}"}}], "hub": []}}"#));
    }
    moved(&old, &s);
    let place = |id: i64| fs::read_to_string(conf::data().join(format!("site/{id}.json"))).map(|s| parse(&s)).unwrap_or_default();
    assert_eq!((&place(40)["job"], &place(40)["sites"][0]["branch"]), (&json!(40), &json!("plop-41")));
    assert_eq!((&place(41), &place(42)["sites"][0]["branch"]), (&Value::Null, &json!("plop-42")), "둘째부터는 제자리에 둔다");
}

#[test]
fn what_was_left_to_ship_stays_as_a_button() {
    let (s, old) = (new_plop(), OldPlop::full());
    moved(&old, &s);
    let left = |job: i64| (s.get(&format!("ship:{job}"))["phase"].clone(), s.get(&format!("ship:{job}"))["what"].clone());
    assert_eq!(left(7), (json!("quiet"), json!("주문 화면을 사이트에")), "결과에 적어 둔 것");
    assert!(s.get("ship:8").is_null(), "이미 올린 것은 다시 묻지 않는다");
    assert_eq!(left(9), (json!("quiet"), json!("휴무일을 아이폰 앱에")), "나중에 하기로 한 것");
    assert_eq!(s.get("phasestory:9"), json!({"plan": "휴무일을 넣기로 했어요.", "steps": ["달력을 고쳤어요."], "until": DAY as i64 + 90}));
    assert!(s.get("phasestory:8").is_null(), "그 뒤에 더 한 일의 옛 설명은 두고 온다");
    assert_eq!(count(&s, "SELECT COUNT(*) AS n FROM asks WHERE kind='올리기'"), 0, "지나간 질문을 다시 띄우지 않는다");
}

#[test]
fn what_was_running_is_stopped_and_can_be_tried_again() {
    let (s, old) = (new_plop(), OldPlop::full());
    let r = moved(&old, &s);
    let stopped: Vec<i64> = s.q("SELECT id FROM jobs WHERE status='failed' AND error LIKE '이전 plop%' ORDER BY id", []).iter().map(|j| j.i("id")).collect();
    assert_eq!(stopped, [3, 5, 6]);
    assert!(line(&r.brought, "맡긴 일").say.contains("작업 3개는 멈춘 상태로"));
    let j = s.job(3).unwrap();
    assert_eq!((j.json("notes").as_array().unwrap().len(), j.b("followup")), (2, false));
    assert_eq!(s.get("later:3"), json!(["가까운 역도 적어 줘", "바다가 보이는 곳만"]), "하려던 말은 잃지 않는다");
    assert_eq!((&s.get("execution:3")["state"], &s.get("execution:3")["can_retry"]), (&json!("action"), &json!(true)));
    assert_eq!(s.get("execution:2")["state"], "waiting", "저절로 다시 하지 않는다");
    // 켤 때 하던 일을 되돌리는 것도 이 일들을 다시 돌리지 않는다
    s.recover();
    assert_eq!(count(&s, "SELECT COUNT(*) AS n FROM jobs WHERE status IN ('planning','queued','running')"), 0);
    assert_eq!(s.job(4).unwrap().s("status"), "done");
    let open: Vec<i64> = s.q("SELECT id FROM asks WHERE status='pending'", []).iter().map(|a| a.i("id")).collect();
    assert_eq!((line(&r.left, "답을 기다리던 질문").n, open), (1, vec![3]), "끝난 일의 고르기는 여기서도 답할 수 있다");
    let said = s.one("SELECT done,failed,text FROM talk WHERE id=4", []).unwrap();
    assert!(said.i("done") == 1 && said.i("failed") == 1 && !said.s("text").is_empty());
    // 코드 일의 자리는 하루 뒤에 치우는 시계를 다시 센다. 모르는 상태가 있어도 읽힌다
    let place = parse(&fs::read_to_string(conf::data().join("site/3.json")).unwrap());
    assert!(num(&place["sites"][0]["opened"]) > now() - 60.0 && place["sites"][1]["state"] == "left" && place["hub"] == json!([]));
    assert!(conf::data().join("handoff/3.json").exists() && !conf::data().join("handoff/1.json").exists());
}

#[test]
fn nothing_runs_by_itself_after_the_move() {
    let (s, old) = (new_plop(), OldPlop::full());
    let r = moved(&old, &s);
    assert_eq!(count(&s, "SELECT COUNT(*) AS n FROM sched WHERE status='on'"), 0);
    let first = s.one("SELECT status,last_note,rule,thread,until FROM sched WHERE id=1", []).unwrap();
    assert_eq!((first.s("status"), first.s("last_note")), ("paused", crate::schedule::row::BROUGHT_IS_OFF));
    assert!(first.b("rule") && !first.b("thread"));
    assert_eq!(s.get("sched_more:1"), json!({"thread": 1, "until": DAY * 2.0}));
    assert_eq!(s.get("addons_on"), json!({"tide": false}));
    let conf = s.get("signals_conf");
    assert!(crate::signals::IDS.iter().all(|id| conf["sources"][*id]["on"] == false));
    assert_eq!((&conf["sources"]["mail"]["do"], &conf["server_user"][0]), (&json!("ask"), &json!("https://shop.example")));
    assert_eq!((&s.get("suggest_conf")["on"], s.get("watch_controls")), (&json!(false), json!([])));
    assert_eq!(line(&r.off, "꺼지면 알림 받기").names, ["오븐 화면", "gone"]);
    // 스스로 AI 에게 맡길 메모가 없다. 읽던 것은 센다
    assert_eq!(count(&s, "SELECT COUNT(*) AS n FROM memos WHERE state='reading' OR redo=1 OR ponder_n=0 OR pondered_at IS NULL"), 0);
    assert!(line(&r.brought, "메모").say.contains("메모 1개는 멈춘 상태로"));
    assert_eq!(line(&r.off, "내 기능").names, ["물때 알림"]);
    assert_eq!(sorted(&line(&r.off, "지켜보기").names), ["메일", "서버"]);
    assert_eq!((line(&r.off, "예약").n, line(&r.off, "새 자료 찾아 오기").n), (1, 1));
}

#[test]
fn the_old_folder_stays_as_it_was_while_the_old_plop_runs() {
    let (s, old) = (new_plop(), OldPlop::full());
    // 켜져 있는 plop 은 새로 적은 것을 -wal 에만 두고 있다
    old.db.execute_batch("PRAGMA wal_autocheckpoint=0").unwrap();
    old.put("talk", json!({"id": 50, "role": "me", "text": "방금 적은 말", "at": DAY + 900.0}));
    let before = print(&old.work);
    let r = moved(&old, &s);
    assert_eq!(s.one("SELECT text FROM talk WHERE id=50", []).unwrap().s("text"), "방금 적은 말");
    assert_eq!(r.until, DAY + 900.0);
    assert_eq!(print(&old.work), before);
    old.put("talk", json!({"id": 51, "role": "me", "text": "그다음 말", "at": DAY})); // 잠그지도 않았다
    let left: Vec<String> =
        fs::read_dir(conf::data()).unwrap().flatten().map(|e| e.file_name().into_string().unwrap()).filter(|n| n.starts_with("moving-")).collect();
    assert!(left.is_empty(), "{left:?}");
}

#[test]
fn a_look_writes_nothing_and_says_the_same_as_the_move() {
    let (s, old) = (new_plop(), OldPlop::full());
    tables::ready(&s);
    s.lock().execute_batch("PRAGMA wal_checkpoint(TRUNCATE)").unwrap();
    let before = print(&conf::data());
    let look = records(&s, &Ask { dry: true, ..ask(&old) }).unwrap_or_else(|e| panic!("{}", e.msg));
    assert_eq!(print(&conf::data()), before);
    assert!(look.dry && !look.restart);
    let real = moved(&old, &s);
    let told = |r: &Report| json!([r.brought, r.off, r.left, r.again, r.hurt]);
    assert_eq!(told(&look), told(&real));
    assert!(look.say().starts_with("가져올 것을 미리 봤어요.") && real.say().starts_with("가져왔어요."));
}

#[test]
fn it_can_be_done_again_until_something_is_changed_here() {
    let (s, old) = (new_plop(), OldPlop::full());
    let first = moved(&old, &s);
    let all = |s: &Store| tables::names().map(|t| s.q(&format!("SELECT * FROM {t} ORDER BY rowid"), []).len()).collect::<Vec<_>>();
    let rows = all(&s);
    old.put("talk", json!({"id": 60, "role": "me", "text": "그사이에 한 말", "at": DAY}));
    let again = moved(&old, &s);
    assert_eq!(all(&s).iter().sum::<usize>(), rows.iter().sum::<usize>() + 1);
    assert_eq!(line(&again.brought, "대화").n, line(&first.brought, "대화").n + 1);
    assert!(!again.left.iter().any(|l| l.what.starts_with("여기서")), "{:?}", again.left);

    s.x("UPDATE threads SET title='여기서 고친 제목' WHERE id=1", []);
    fs::write(conf::data().join("memory/me.md"), "여기서 고친 기억").unwrap();
    conf::save(json!({"parallel": 5})).unwrap();
    let no = records(&s, &ask(&old)).map(|_| ()).unwrap_err();
    assert_eq!((no.code, s.one("SELECT title FROM threads WHERE id=1", []).unwrap().s("title")), (409, "여기서 고친 제목"));
    let look = records(&s, &Ask { dry: true, ..ask(&old) }).unwrap_or_else(|e| panic!("{}", e.msg));
    assert!(look.next[0].contains("여기서 바뀐 것이 있어요"), "{:?}", look.next);

    let over = records(&s, &Ask { over: true, ..ask(&old) }).unwrap_or_else(|e| panic!("{}", e.msg));
    assert_eq!(s.one("SELECT title FROM threads WHERE id=1", []).unwrap().s("title"), "배달 칸 넣기");
    assert_eq!(line(&over.left, "여기서 고친 파일").names, ["memory/me.md"]);
    assert_eq!(line(&over.left, "여기서 정한 설정").names, ["parallel"]);
    assert_eq!((fs::read_to_string(conf::data().join("memory/me.md")).unwrap().as_str(), &conf::get()["parallel"]), ("여기서 고친 기억", &json!(5)));
    let kept = Store::open(&shelved().join("plop.db"), Arc::default()).unwrap();
    assert_eq!(kept.one("SELECT title FROM threads WHERE id=1", []).unwrap().s("title"), "여기서 고친 제목", "바꾸기 앞의 기록은 따로 남는다");
}

#[test]
fn a_plop_in_use_is_not_overwritten_unasked() {
    let (s, old) = (new_plop(), OldPlop::full());
    tables::ready(&s);
    s.ins("INSERT INTO talk(role,text,at) VALUES('me','새 plop 에서 한 말',1)", []);
    let no = records(&s, &ask(&old)).map(|_| ()).unwrap_err();
    assert!(no.code == 409 && no.msg.contains("대화 1개"), "{}", no.msg);
    assert_eq!(count(&s, "SELECT COUNT(*) AS n FROM talk"), 1);
}

#[test]
fn what_was_done_here_does_not_stick_to_old_work_of_the_same_number() {
    let (s, old) = (new_plop(), OldPlop::full());
    s.ins("INSERT INTO jobs(id,title,status,created) VALUES(3,'여기서 먼저 한 일','done',1)", []);
    s.set("ship:3", json!({"what": "이 plop 의 것"}));
    s.set("paused", json!({"on": true}));
    for file in ["site/3.json", "site/1.json", "handoff/3-baton.md", "changes/3.json"] {
        write_file(&conf::data().join(file), b"{}").unwrap();
    }
    let has = |rel: &str| conf::data().join(rel).exists();
    assert_eq!(records(&s, &ask(&old)).map(|_| ()).unwrap_err().code, 409);
    records(&s, &Ask { over: true, dry: true, ..ask(&old) }).unwrap_or_else(|e| panic!("{}", e.msg));
    assert!(has("site/1.json") && !s.get("ship:3").is_null(), "보기만 할 때는 치우지 않는다");

    let r = records(&s, &Ask { over: true, ..ask(&old) }).unwrap_or_else(|e| panic!("{}", e.msg));
    assert!(s.get("ship:3").is_null() && s.get("paused")["on"] == true, "이 컴퓨터의 것은 그대로다");
    assert!(!r.left.iter().any(|l| l.what.starts_with("여기서")), "{:?}", r.left);
    assert!(fs::read_to_string(conf::data().join("site/3.json")).unwrap().contains("plop-3"));
    assert_eq!(["site/1.json", "handoff/3-baton.md", "changes/3.json"].map(has), [false; 3]);
    let shelf = shelved();
    assert!(["plop.db", "site/3.json", "handoff/3-baton.md", "changes/3.json"].iter().all(|f| shelf.join(f).is_file()));
}

#[test]
fn a_plop_that_is_answering_is_left_alone() {
    let (s, old) = (new_plop(), OldPlop::full());
    let live = |dry| records(&s, &Ask { port: 1, over: true, dry, ..ask(&old) }).map(|_| ()).map_err(|e| e.code);
    let said = s.ins("INSERT INTO talk(role,text,at,done) VALUES('hub','답하는 중',1,0)", []);
    assert_eq!((live(false), live(true)), (Err(409), Ok(())), "보는 것은 언제든 된다");
    s.x("UPDATE talk SET done=1 WHERE id=?", [said]);
    let id = s.ins("INSERT INTO jobs(title,status,created) VALUES('하는 일','running',1)", []);
    assert_eq!(live(false), Err(409));
    s.x("UPDATE jobs SET status='done' WHERE id=?", [id]);
    assert_eq!(live(false), Ok(()));
}

#[test]
fn a_move_that_stops_halfway_puts_the_files_back() {
    let (_s, shelf) = (new_plop(), conf::data().join("backups/x"));
    let (one, new) = (conf::data().join("site/1.json"), conf::data().join("site/2.json"));
    write_file(&one, b"{}").unwrap();
    let aside = files::Aside::take(Some(&shelf)).unwrap();
    assert!(!one.exists());
    write_file(&new, b"{}").unwrap();
    drop(aside);
    assert!(one.exists() && !new.exists() && !shelf.join("site").exists());
}

#[test]
fn new_work_does_not_take_the_number_of_old_work() {
    let (s, old) = (new_plop(), OldPlop::full());
    moved(&old, &s);
    let id = s.ins("INSERT INTO jobs(title,status,created) VALUES('새 일','done',1)", []);
    assert_eq!(id, 2001, "두 plop 이 함께 켜져 있어도 겹치지 않게 띄운다");
    records(&s, &Ask { over: true, ..ask(&old) }).unwrap_or_else(|e| panic!("{}", e.msg));
    assert_eq!(s.ins("INSERT INTO jobs(title,status,created) VALUES('또 새 일','done',1)", []), 2002, "지운 일의 번호도 다시 쓰지 않는다");
}

#[test]
fn a_record_from_before_threads_gets_them() {
    let (s, old) = (new_plop(), OldPlop::first());
    let r = moved(&old, &s);
    let threads = s.q("SELECT title,archived_at,(SELECT ref FROM thread_items i WHERE i.thread=threads.id) AS job FROM threads ORDER BY id", []);
    let seen: Vec<(&str, bool, i64)> = threads.iter().map(|t| (t.s("title"), t.b("archived_at"), t.i("job"))).collect();
    assert_eq!(seen, [("식빵 반죽 표 만들기", true, 1), ("가게 앞 안내문", false, 2)]);
    assert!(line(&r.brought, "스레드").say.contains("일 2개에는 스레드를"));
    let states: Vec<String> = s.q("SELECT state FROM memos ORDER BY id", []).iter().map(|m| m.s("state").into()).collect();
    assert_eq!(states, ["kept", "applied", "folded"]);
    assert_eq!(s.one("SELECT think FROM memos WHERE id=1", []).unwrap().json("think")["gist"], "겨울에는 물을 데워요.");
    assert!(s.get("born").is_null(), "새로 만든 자료로 치면 기본값이 달라진다");
}

/// 그 표가 쓰는 쪽 하나를 못 읽게 만든다. 앞에서부터 센 자리.
fn tear(db: &Path, table: &str, nth: usize) {
    let c = rusqlite::Connection::open(db).unwrap();
    c.execute_batch("PRAGMA wal_checkpoint(TRUNCATE)").unwrap();
    let size = c.query_row("PRAGMA page_size", [], |r| r.get::<_, i64>(0)).unwrap() as usize;
    let root = c.query_row("SELECT rootpage FROM sqlite_master WHERE name=?", [table], |r| r.get::<_, i64>(0)).unwrap() as usize;
    drop(c);
    let mut all = fs::read(db).unwrap();
    let at = (root - 1) * size;
    assert_eq!(all[at], 5, "쪽이 여럿이어야 한다");
    let cell = u16::from_be_bytes([all[at + 12 + nth * 2], all[at + 13 + nth * 2]]) as usize;
    let leaf = u32::from_be_bytes(all[at + cell..at + cell + 4].try_into().unwrap()) as usize;
    all[(leaf - 1) * size..leaf * size].fill(0xEE);
    fs::write(db, all).unwrap();
}

#[test]
fn a_torn_record_gives_what_can_still_be_read() {
    let (s, mut old) = (new_plop(), OldPlop::full());
    for id in 100..400 {
        old.put("talk", json!({"id": id, "role": "me", "text": format!("{id}번째 말 {}", "가".repeat(120)), "at": DAY}));
    }
    old.db = rusqlite::Connection::open_in_memory().unwrap(); // 옛 plop 을 껐다
    tear(&old.dir.join("plop.db"), "talk", 3);
    let r = moved(&old, &s);
    let (here, lost) = (count(&s, "SELECT COUNT(*) AS n FROM talk"), line(&r.hurt, "대화").n as i64);
    assert!(here > 250 && lost > 0 && here + lost == 304, "{here} + {lost}");
    assert_eq!(count(&s, "SELECT MAX(id) AS n FROM talk"), 399, "깨진 자리 뒤의 것도 읽는다");
    assert_eq!(line(&r.brought, "스레드").n, 4);
}

#[test]
fn a_record_that_does_not_open_is_read_from_its_backup() {
    let (s, mut old) = (new_plop(), OldPlop::full());
    old.db.execute_batch("PRAGMA wal_checkpoint(TRUNCATE)").unwrap();
    old.db = rusqlite::Connection::open_in_memory().unwrap();
    let whole = fs::read(old.dir.join("plop.db")).unwrap();
    old.file("plop.db", "이것은 기록이 아니다".repeat(500));
    let none = records(&s, &ask(&old)).map(|_| ()).unwrap_err();
    assert!(none.code == 400 && none.msg.contains("백업도 없어요"), "{}", none.msg);
    let pack = |name: &str, body: &[u8]| {
        old.file(&format!("backups/{name}"), "");
        let mut z = zip::ZipWriter::new(fs::File::create(old.dir.join("backups").join(name)).unwrap());
        z.start_file(concat!("hu", "b.db"), zip::write::SimpleFileOptions::default()).unwrap();
        std::io::Write::write_all(&mut z, body).unwrap();
        z.finish().unwrap();
    };
    pack("plop-백업-20261013-040000.zip", &whole);
    pack("plop-백업-20261014-040000.zip", b"broken");
    let r = moved(&old, &s);
    assert!(r.backup.is_some() && r.say().contains("백업에서 읽었어요"));
    assert_eq!(line(&r.brought, "맡긴 일").n, 9);
}

#[test]
fn secrets_stay_where_they_are_and_are_named() {
    let (s, old) = (new_plop(), OldPlop::full());
    let r = moved(&old, &s);
    assert_eq!(line(&r.again, "키 보관소의 키").names, ["bread-ai"]);
    assert_eq!(line(&r.again, "키나 다른 계정으로 쓰던 AI").names, ["mail"]);
    assert_eq!(line(&r.again, "secrets 폴더의 파일").names, ["push.p8"]);
    assert_eq!(line(&r.again, "설정에 적혀 있던 비밀 값").names, ["notify.ntfy_token"]);
    let mut bodies = print(&conf::data()).into_keys().filter(|p| p.is_file()).map(|p| fs::read(p).unwrap());
    let holds = |b: &[u8], word: &str| b.windows(word.len()).any(|w| w == word.as_bytes());
    assert!(!bodies.any(|b| holds(&b, "tk_0123456789abcdef") || holds(&b, "PRIVATE KEY")));
    assert!(!r.say().contains("tk_"));
}

#[test]
fn only_settings_that_still_mean_something_come_over() {
    let (s, old) = (new_plop(), OldPlop::full());
    let shot = old.dir.parent().unwrap().join("tools/appshot.mjs");
    fs::create_dir_all(shot.parent().unwrap()).unwrap();
    fs::write(&shot, "// 옛 판의 화면 찍기").unwrap();
    let r = moved(&old, &s);
    let c = parse(&fs::read_to_string(conf::data().join("config.json")).unwrap());
    // 이 도구는 윈도우의 plop 에는 담기지 않는다(build.rs)
    assert_eq!(crate::toolkit::ours(&shot), !cfg!(windows), "이어 하는 대화는 옛 도구를 그대로 부른다");
    fs::write(&shot, "// 누가 고친 것").unwrap();
    assert!(!crate::toolkit::ours(&shot));
    assert_eq!((&c["owner"]["name"], &c["parallel"], &c["lang"], &c["notify"]["push"]), (&json!("빵집 주인"), &json!(3), &json!("ko"), &json!(true)));
    assert_eq!(c["work_dir"], json!(old.work.to_string_lossy()), "적어 두지 않은 작업 폴더를 찾아 적는다");
    assert_eq!((&c["workshop"], &c["evolve"]["on"], &s.get("evolve")["trials"][0]["jobs"]["2"]), (&json!("_AI작업실"), &json!(true), &json!(1)));
    assert_eq!(c["permissions"], json!({"secret": "ask", "web": "allow"}), "비밀 파일을 읽을 때의 방식은 비밀이 아니다");
    assert_eq!((&c["engines"]["mail"]["key"], &c["engines"]["local"]["type"], &c["engines"]["odd"]), (&json!("bread-ai"), &json!("openai"), &Value::Null));
    assert_eq!(c["link"], json!({"relay": "wss://relay.example"}));
    assert_eq!(sorted(&line(&r.left, "설정 칸").names), ["app_bundle", "channels.bell", "engines.odd", "port"]);
    assert_eq!(line(&r.left, "새 plop 에서 지원하지 않는 기록").names, ["skills"]);
    assert_eq!(line(&r.left, "맡아 둔 말").names, ["내일 장보기 목록"]);
    let results = line(&r.brought, "결과 파일");
    assert!(results.n == 1 && results.say.contains("1개는 그 자리에 없어요"), "{}", results.say);
}

#[test]
fn messengers_come_over_switched_off_and_without_their_keys() {
    let (s, old) = (new_plop(), OldPlop::full());
    let r = moved(&old, &s);
    assert_eq!(line(&r.off, "메신저").names, ["telegram"], "꺼 두었던 것은 세지 않는다");
    let c = parse(&fs::read_to_string(conf::data().join("config.json")).unwrap())["channels"].clone();
    assert_eq!(c["telegram"], json!({"type": "telegram", "chat_id": 41, "events": ["ask"], "off": true}));
    assert_eq!((&c["slack"]["key"], &c["slack"]["off"], &c["bell"]), (&json!("slack-bot"), &json!(true), &Value::Null));
}

#[test]
fn what_was_added_comes_over_whole_and_keys_go_to_the_key_store() {
    let (s, old) = (new_plop(), OldPlop::full());
    let r = moved(&old, &s);
    let names = |what: &str| line(&r.brought, what).names.clone();
    assert_eq!(
        (names("추가한 패키지"), names("작업에 연결하는 내 스킬"), names("받은 MCP 서버")),
        (vec!["maps".into()], vec!["반죽 재기".into()], vec!["notes".into()])
    );
    assert_eq!(line(&r.left, "알 수 없는 패키지").names, ["odd"]);
    let has = |f: &str| conf::data().join(f).is_file();
    assert!(["bundle/maps/.claude-plugin/plugin.json", "bundle/maps/.plop-source.json", "bundle/maps/skills/road/SKILL.md"].iter().all(|f| has(f)));
    assert!(has("bundle/mine/skills/반죽 재기/SKILL.md") && !conf::data().join("bundle/odd").exists());
    assert!(!conf::data().join("extend/staging").exists(), "붙이지 않은 것은 두고 온다");
    let kept = fs::read_to_string(conf::data().join("extend/mcp/notes.json")).unwrap();
    assert!(!kept.contains("nk_0123456789") && parse(&kept)["server"] == json!({"command": "notes"}), "{kept}");
    assert!(crate::os::secret_get("mcp-notes").is_some_and(|k| String::from_utf8_lossy(&k).contains("nk_0123456789")));
    assert_eq!(conf::get()["job_kit"]["skip"], json!(["maps"]), "꺼 둔 것은 꺼진 채다");
    let door = json!({"hosts": ["plop.bakery.example"], "team": "bakery", "owners": ["baker@example.com"], "aud": null});
    assert_eq!(conf::get()["access"], door, "제 도메인으로 여는 길도 이어진다");
}

#[test]
fn packs_from_the_old_list_keep_joining_the_jobs_they_fit() {
    let (s, old) = (new_plop(), OldPlop::full());
    write_file(&conf::ai_home().join(".claude.json"), br#"{"mcpServers": {"handing": {"command": "a"}, "mine": {"command": "b"}}}"#).unwrap();
    let r = moved(&old, &s);
    assert_eq!(conf::get()["job_kit"]["rules"], json!({"handing": "handing"}), "달아 둔 서버도 전처럼 맞는 일에만 붙는다");
    assert_eq!(line(&r.brought, "이전 plop 목록에 있던 패키지").names, ["docs", "browser", "speed"]);
    let note = |rel: &str| parse(&fs::read_to_string(conf::data().join(rel)).unwrap());
    let docs = note("bundle/docs/.plop-source.json");
    assert_eq!((&docs["received"], &docs["rule"], &docs["about"]), (&json!(true), &json!("docs"), &json!("문서 만드는 법")));
    assert_eq!((&docs["needs"], &docs["sha256"]), (&json!("run"), &json!("그때의 값")), "스스로 명령을 돌리는 것이고, 받은 때의 확인 값을 잇는다");
    let browser = note("bundle/browser/.plop-source.json");
    assert_eq!((&browser["needs"], &browser["about"]), (&json!("read"), &json!("화면 눌러 보기")));
    assert_eq!(browser["sha256"], json!(crate::extend::seal(&conf::data().join("bundle/browser")).unwrap()), "모르던 확인 값은 지금 센다");
    assert_eq!(note("extend/mcp/speed.json")["server"], json!({"command": "speed"}));
    assert!(!conf::data().join("extend/mcp/clicker.json").exists(), "켜야 쓰던 것은 켜지지 않는다");
    moved(&old, &s);
    assert_eq!(note("bundle/docs/.plop-source.json"), docs, "두 번 해도 같다");
}

#[test]
fn a_plop_that_takes_the_place_of_the_old_one_carries_on() {
    let (s, old) = (new_plop(), OldPlop::full());
    old.with_phones();
    let on = std::net::TcpListener::bind("127.0.0.1:0").unwrap();
    old.file("port", on.local_addr().unwrap().port().to_string());
    let take = Ask { instead: true, ..ask(&old) };
    assert_eq!(records(&s, &take).map(|_| ()).unwrap_err().code, 409, "옛 plop 을 먼저 끈다");
    drop(on);
    old.file("port", "1"); // 놓은 문은 함께 도는 다른 시험이 바로 가져갈 수 있다
    let r = records(&s, &take).unwrap_or_else(|e| panic!("{}", e.msg));
    assert_eq!(s.one("SELECT status FROM sched WHERE id=1", []).unwrap().s("status"), "on");
    assert_eq!(s.get("sched_more:1"), json!({"thread": 1, "until": DAY * 2.0}));
    assert_eq!((s.get("addons_on"), s.get("watch_controls")), (old_kv(&old, "addons_on"), old_kv(&old, "watch_controls")));
    assert_eq!(s.get("signals_conf"), old_kv(&old, "signals_conf"));
    assert_eq!(connectors::holders(&s, "calendar"), ["claude"], "일정을 물으면 처음부터 답한다");
    assert!(count(&s, "SELECT COUNT(*) AS n FROM memos WHERE state='reading' OR redo=1") > 0, "읽던 메모는 이어 읽는다");
    assert_eq!(r.off.iter().map(|l| l.what.as_str()).collect::<Vec<_>>(), ["메신저"], "봇 키는 다시 넣어야 한다");
    assert_eq!(line(&r.brought, "연결된 폰").names, ["부엌 폰", "거실 폰"]);
    assert!(r.left.iter().all(|l| l.what != "연결된 폰") && conf::data().join("link/devices.json").is_file());
}

fn old_kv(old: &OldPlop, k: &str) -> Value {
    Old::open(old.dir.clone()).unwrap().get(k)
}

#[test]
fn where_each_code_job_works_is_remembered() {
    let (s, old) = (new_plop(), OldPlop::full());
    moved(&old, &s);
    // 일마다 고른 것이 먼저고, 없으면 그 일을 만든 부탁에서 고른 것
    assert_eq!(["site:job:3", "site:job:2", "site:job:4"].map(|k| s.get(k)), [json!("direct"), json!("reuse:3"), json!("reuse:3")]);
}

#[cfg(unix)]
#[test]
fn a_link_to_elsewhere_is_named_and_not_followed() {
    let (s, old) = (new_plop(), OldPlop::full());
    fs::write(old.work.join("밖.md"), "자료 폴더 밖의 글").unwrap();
    std::os::unix::fs::symlink(old.work.join("밖.md"), old.dir.join("memory/밖.md")).unwrap();
    let r = moved(&old, &s);
    assert_eq!(line(&r.left, "바로 가기").names, ["memory/밖.md"]);
    assert!(!conf::data().join("memory/밖.md").exists());
}

#[test]
fn a_lost_work_folder_is_asked_for() {
    let (s, old) = (new_plop(), OldPlop::full());
    fs::rename(old.work.join("_AI작업실"), old.work.join("옮긴 곳")).unwrap();
    let look = |work: Option<String>| records(&s, &Ask { dry: true, work, ..ask(&old) });
    let r = look(None).unwrap_or_else(|e| panic!("{}", e.msg));
    assert!(r.next[0].contains("작업 폴더를 찾지 못했어요"), "{:?}", r.next);
    assert_eq!(look(Some("/없는/곳".into())).map(|_| ()).unwrap_err().code, 400);
    fs::create_dir_all(old.work.join("새집/_AI작업실/결과")).unwrap();
    let r = look(Some(old.work.join("새집").to_string_lossy().into())).unwrap_or_else(|e| panic!("{}", e.msg));
    assert!(r.next.is_empty(), "{:?}", r.next);
}

#[test]
fn a_wrong_folder_is_refused_in_words() {
    let s = new_plop();
    let empty = temp::folder("moving-empty");
    let no = |from: &str| records(&s, &Ask { from: from.into(), ..Ask::default() }).map(|_| ()).unwrap_err();
    assert_eq!(no("").code, 400);
    assert!(no(&empty.to_string_lossy()).msg.contains("찾지 못했어요"));
    assert!(no(&conf::data().to_string_lossy()).msg.contains("지금 쓰는 자료 폴더"));
    assert!(no(r"\\server\share\data").msg.contains("네트워크 폴더"));
}

#[test]
fn phones_come_over_only_once_the_old_plop_is_off() {
    let (s, old) = (new_plop(), OldPlop::full());
    assert_eq!(phones(&ask(&old)).map(|_| ()).unwrap_err().code, 409, "짝지은 폰이 없다");
    old.with_phones();
    let r = moved(&old, &s);
    assert_eq!(line(&r.left, "연결된 폰").names, ["부엌 폰", "거실 폰"]);
    assert!(!conf::data().join("link/devices.json").exists(), "기록을 옮긴다고 폰까지 옮기지는 않는다");

    let on = std::net::TcpListener::bind("127.0.0.1:0").unwrap();
    old.file("port", on.local_addr().unwrap().port().to_string());
    assert!(moved(&old, &s).awake);
    assert_eq!(phones(&ask(&old)).map(|_| ()).unwrap_err().code, 409);
    let look = phones(&Ask { dry: true, ..ask(&old) }).unwrap_or_else(|e| panic!("{}", e.msg));
    assert!(look.awake && !conf::data().join("link").exists());
    drop(on);

    let r = phones(&ask(&old)).unwrap_or_else(|e| panic!("{}", e.msg));
    assert_eq!(line(&r.brought, "연결된 폰").names, ["부엌 폰", "거실 폰"]);
    let told = r.say();
    assert!(told.contains("다시 연결하지 않아도") && told.contains("연결이 충돌해서"), "{told}");
    let list = fs::read_to_string(conf::data().join("link/devices.json")).unwrap();
    assert!(!list.contains("push.example") && !list.contains(&"A".repeat(22)), "알림 열쇠는 파일에 적지 않는다");
    phones(&ask(&old)).unwrap_or_else(|e| panic!("{}", e.msg));
    assert_eq!(parse(&fs::read_to_string(conf::data().join("link/devices.json")).unwrap())["devices"].as_array().unwrap().len(), 2, "두 번 해도 둘이다");
}

#[test]
fn only_a_person_at_this_computer_may_call_it() {
    temp::data("moving");
    let (p, old) = (Plop::new(), OldPlop::full());
    let body = json!({"from": old.from(), "dry": true});
    assert_eq!(p.call("POST", "/internal/moving", body.clone()), Err(403), "폰에서는 안 된다");
    let rq = Rq::new("POST", "/internal/moving", Default::default(), body.to_string().into(), Peer::Local(([127, 0, 0, 1], 50000).into()));
    let Ok(Reply::Json(v)) = call(&p.app, &rq, |ask| records(&p.app.store, ask)) else { panic!("JSON 이어야 한다") };
    assert!(v["dry"] == true && v["say"].as_str().unwrap().contains("스레드 4개"), "{v}");
    assert!(guard::for_people("/internal/moving") && guard::for_people("/internal/moving/phones"), "맡긴 일은 부르지 못한다");
}

#[test]
fn the_command_reads_its_words() {
    let of = |line: &str| read(&line.split(' ').map(String::from).collect::<Vec<_>>());
    let (a, phones) = of("/old/data --dry-run --work /w --over --instead").unwrap();
    assert_eq!((a.from.as_str(), a.dry, a.work.as_deref(), a.over, a.instead, phones), ("/old/data", true, Some("/w"), true, true, false));
    assert!(of("--phones /old/data").unwrap().1);
    for wrong in ["", "--dry-run", "/a /b", "/a --work", "/a --what"] {
        assert!(of(wrong).is_none(), "{wrong}");
    }
}

#[test]
fn what_is_told_is_also_told_in_english() {
    let (s, old) = (new_plop(), OldPlop::full());
    old.with_phones();
    let first = moved(&old, &s);
    s.x("UPDATE threads SET title='고친 제목' WHERE id=1", []);
    let look = records(&s, &Ask { dry: true, ..ask(&old) }).unwrap_or_else(|e| panic!("{}", e.msg));
    let taken = phones(&ask(&old)).unwrap_or_else(|e| panic!("{}", e.msg));
    let lines = |r: &Report| {
        [&r.brought, &r.off, &r.left, &r.again].into_iter().flatten().flat_map(|l| [l.what.clone(), l.say.clone()]).chain(r.next.clone()).collect::<Vec<_>>()
    };
    let told: Vec<String> = [&first, &look, &taken].into_iter().flat_map(lines).chain(super::tables::NOTES.map(String::from)).collect();
    // 실제 폴더 이름은 번역하지 않는다. 임시 경로에 한글이 있어도 안내 문구만 검사한다.
    let source = old.work.to_string_lossy();
    assert_eq!(without_english(told.iter().map(|s| s.replace(source.as_ref(), "source-folder"))), Vec::<String>::new());
    let no = |from: &str| records(&s, &Ask { from: from.into(), ..Ask::default() }).map(|_| ()).unwrap_err().msg;
    let again = records(&s, &ask(&old)).map(|_| ()).unwrap_err().msg;
    assert_eq!(without_english([no(""), no("/없는/곳"), no(r"\\a\b"), no(&conf::data().to_string_lossy()), again]), Vec::<String>::new());
    let english = axum::http::HeaderMap::from_iter([("x-plop-lang".parse().unwrap(), axum::http::HeaderValue::from_static("en"))]);
    let say = crate::i18n::during(&english, || taken.say());
    assert!(say.starts_with("Everything below came over.") && say.contains("Brought over\n  Paired phones (2): 부엌 폰, 거실 폰"), "{say}");
}
