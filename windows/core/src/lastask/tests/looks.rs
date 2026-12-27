//! 보기만 하려던 동작을 여쭙는 카드의 글과, 그 허락이 통하는 때.
use super::*;
use std::path::Path;

/// 2004번 일에서 정말로 뜬 카드. '명령 1개를 실행할까요?' 로는 무슨 부탁인지 알 수 없었다.
fn peek(s: &Shop) -> Item {
    Item {
        ask: "plop 기록을 봐도 될까요?".into(),
        title: "plop 기록 보기".into(),
        line: "대화와 작업 기록이 AI에게 보여요. 바뀌는 것은 없어요.".into(),
        why: "표 목록과 폴더 구조 확인하기".into(),
        ..s.bash(1, "sqlite3 -readonly \"/x/plop.db\" \".tables\"; ls -la /x", "")
    }
}

fn shown(rec: &Rec) -> Value {
    let s = crate::store::memory_store();
    let j = s.job(s.add_job(crate::store::NewJob { title: "표 만들기".into(), ..Default::default() })).unwrap();
    let id = settle::ask(&s, &j, rec, &words::lines(rec));
    need_of(&s.ask(id).unwrap())
}

#[test]
fn the_title_says_what_will_be_done_and_the_text_says_why() {
    let s = shop();
    let n = shown(&of(vec![], vec![peek(&s)]));
    assert_eq!(n["text"], "plop 기록을 볼까요?");
    assert_eq!(n["line"], "대화와 작업 기록이 AI에게 보여요. 바뀌는 것은 없어요.\nAI가 적은 까닭: 표 목록과 폴더 구조 확인하기.");
    assert_eq!(
        (&n["open"], &n["items"][0]["text"], &n["items"][0]["line"]),
        (&json!(true), &json!("plop 기록 보기"), &json!("")),
        "펼친 자리에서 되풀이하지 않는다"
    );
    assert!(n["items"][0]["detail"].as_str().unwrap().contains("sqlite3 -readonly"), "명령은 그대로 보인다");
    assert_eq!(n["acts"][0]["label"], "보기", "단추는 하는 일의 이름");

    let bare = Item { why: String::new(), ..peek(&s) };
    assert!(shown(&of(vec![], vec![bare]))["line"].as_str().unwrap().ends_with("AI가 까닭은 적지 않았어요."));
    // 설명이 AI 의 말뿐인 명령은 까닭으로만 한 번 적는다
    let odd =
        Item {
            ask: "이 명령을 실행해도 될까요?".into(), title: "이 명령 실행하기".into(), line: "화면 찍기".into(), why: "화면 찍기".into(), ..peek(&s)
        };
    assert_eq!(shown(&of(vec![], vec![odd]))["line"], "AI가 적은 까닭: 화면 찍기.");
    let gone = Item { ask: "파일을 지워도 될까요?".into(), title: "파일 지우기".into(), grave: true, ..peek(&s) };
    let n = shown(&of(vec![], vec![gone.clone()]));
    assert_eq!((&n["text"], &n["acts"][0]["label"], &n["grave"]), (&json!("파일을 지울까요?"), &json!("지우기"), &json!(true)));

    // 여럿이거나 원본에 넣기와 함께면 하나의 이름으로 부르지 않고 저마다 적는다
    let two = shown(&of(vec![], vec![peek(&s), Item { id: "a2".into(), ..gone }]));
    assert_ne!(two["text"], "plop 기록을 볼까요?");
    for part in ["'plop 기록 보기'가 들어 있어요.", "'파일 지우기'가 들어 있어요.", "AI가 적은 까닭"] {
        assert!(two["line"].as_str().unwrap().contains(part), "{part}: {two}");
    }
    assert!(two["items"][0]["line"].as_str().unwrap().contains("까닭"));
    let with = shown(&of(vec![s.seat()], vec![peek(&s)]));
    assert_eq!(with["text"], "고친 책방을 원본에 넣고 명령도 실행할까요?");
    assert!(with["line"].as_str().unwrap().contains("'plop 기록 보기'가 들어 있어요."));

    let all: Vec<String> = [&n, &two, &with]
        .iter()
        .flat_map(|n| [&n["text"], &n["line"]])
        .map(|v| {
            st(v).replace("책방", "Books").replace("표 목록과 폴더 구조 확인하기", "look").replace("plop 기록 보기", "look").replace("파일 지우기", "delete")
        })
        .collect();
    assert_eq!(without_english(["보기", "보기 1개", "지우기 1개"]), Vec::<String>::new());
    assert_eq!(without_english(all), Vec::<String>::new());
}

#[test]
fn a_look_that_was_not_needed_is_not_asked_but_what_leaves_or_is_lost_always_is() {
    let (st, room) = (crate::store::memory_store(), shop());
    let id = st.add_job(crate::store::NewJob { title: "표".into(), ..Default::default() });
    let left = |text: &str| {
        st.ins("UPDATE jobs SET result_text=? WHERE id=?", rusqlite::params![text, id]);
        let act = |n: i64| Item { id: format!("a{n}"), ..peek(&room) };
        let mut rec = of(vec![], vec![act(1), Item { out: true, ..act(2) }, Item { grave: true, ..act(3) }, act(4)]);
        defer::drop_spare(&st, &mut rec, &st.job(id).unwrap());
        rec.items.iter().map(|x| x.id.clone()).collect::<Vec<_>>().join(" ")
    };
    assert_eq!(left("요약: 했어요\n필요 없음: a1, a2, a3"), "a2 a3 a4");
    assert_eq!(left("요약: 했어요\n- **필요 없음**: a4"), "a1 a2 a3");
    assert_eq!(
        (left("요약: a1 은 했어요"), left("필요 없음: 없음"), left("필요 없음: a11")),
        ("a1 a2 a3 a4".into(), "a1 a2 a3 a4".into(), "a1 a2 a3 a4".into())
    );
}

#[cfg(unix)]
#[test]
fn a_leave_to_look_at_the_diary_of_plop_holds_though_plop_keeps_writing_it() {
    let (dir, other) = (temp::data("diary"), shop());
    std::fs::create_dir_all(&dir).unwrap();
    let mark = |p: &Path| Act::new("Bash", &json!({"command": format!("sqlite3 -readonly \"{}\" .tables", p.display())}), "/").mark();
    for (path, same) in [(conf::data().join("plop.db"), true), (other.dir.join("plop.db"), false), (dir.join("config.json"), false)] {
        let kept = std::fs::read(&path).ok();
        std::fs::write(&path, "하나").unwrap();
        let before = mark(&path);
        std::fs::write(&path, "하나 둘").unwrap();
        assert_eq!(before == mark(&path), same, "{}", path.display());
        kept.map_or_else(|| std::fs::remove_file(&path), |b| std::fs::write(&path, b)).unwrap();
    }
}

/// plop.db 에는 AI 가 쓴 글도 담긴다. 그 글을 돌리는 명령은 내용이 바뀌면 다른 명령이다.
#[cfg(unix)]
#[test]
fn a_leave_does_not_hold_when_what_the_diary_says_would_be_run() {
    let _dir = temp::data("diary-run");
    let db = conf::data().join("plop.db");
    let kept = std::fs::read(&db).ok();
    let mut bad = vec![];
    for cmd in [
        "sqlite3 -readonly DB \"select v from kv\" | sh",
        "sqlite3 -readonly DB \"select v from kv\" | ./head",
        "sqlite3 -readonly DB \"select v from kv\" | xargs -I{} sh -c {}",
        "sh DB",
        "source DB",
    ] {
        let cmd = cmd.replace("DB", &format!("\"{}\"", db.display()));
        let mark = || Act::new("Bash", &json!({"command": cmd}), "/").mark();
        std::fs::write(&db, "하나").unwrap();
        let before = mark();
        std::fs::write(&db, "하나 둘").unwrap();
        if before == mark() {
            bad.push(cmd.clone());
        }
    }
    kept.map_or_else(|| std::fs::remove_file(&db), |b| std::fs::write(&db, b)).unwrap();
    assert!(bad.is_empty(), "{bad:#?}");
}

/// 번호는 차례마다 a1 부터 다시 매겨질 수 있다.
#[test]
fn an_old_result_does_not_withdraw_a_new_question() {
    let (st, room) = (crate::store::memory_store(), shop());
    let id = st.add_job(crate::store::NewJob { title: "표".into(), ..Default::default() });
    let kid = st.add_job(crate::store::NewJob { title: "앞 차례의 갈래".into(), parent: Some(id), ..Default::default() });
    st.ins("UPDATE jobs SET status='done', finished=?, result_text='요약: 했어요\n필요 없음: a1' WHERE id=?", rusqlite::params![now() - 3600.0, kid]);
    st.ins("UPDATE jobs SET status='done', finished=?, result_text='요약: 이번 차례의 결과예요' WHERE id=?", rusqlite::params![now(), id]);
    let mut rec = of(vec![], vec![Item { id: "a1".into(), at: now() - 60.0, ..peek(&room) }]);
    defer::drop_spare(&st, &mut rec, &st.job(id).unwrap());
    assert_eq!(rec.items.len(), 1);
}

#[test]
fn what_plop_says_is_not_cut_by_the_words_of_an_ai() {
    let s = shop();
    for (line, why) in [("서버가 잠깐 멈출 수 있어요.", "서버가 잠깐 멈출"), ("저장소를 보는 사람이 모두 볼 수 있어요.", "보는 사람이 모두")]
    {
        let it = Item { line: line.into(), why: why.into(), ..peek(&s) };
        let said = shown(&of(vec![], vec![it]))["line"].as_str().unwrap().to_string();
        assert!(said.starts_with(line), "{said}");
    }
}
