//! 보기만 하려던 동작을 여쭙는 카드의 글과, 그 허락이 통하는 때.
use super::*;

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
    assert_eq!(n["line"], "이유: 표 목록과 폴더 구조 확인하기\n대화와 작업 기록이 AI에게 보여요. 바뀌는 것은 없어요.");
    assert_eq!(
        (&n["open"], &n["items"][0]["text"], &n["items"][0]["line"]),
        (&json!(true), &json!("plop 기록 보기"), &json!("")),
        "펼친 자리에서 되풀이하지 않는다"
    );
    assert!(n["items"][0]["detail"].as_str().unwrap().contains("sqlite3 -readonly"), "명령은 그대로 보인다");
    assert_eq!(n["acts"][0]["label"], "보기", "단추는 하는 일의 이름");

    let bare = Item { why: String::new(), ..peek(&s) };
    assert!(shown(&of(vec![], vec![bare]))["line"].as_str().unwrap().starts_with("AI가 이유를 적지 않았어요.\n대화와"));
    // 설명이 AI 의 말뿐인 명령은 이유로만 한 번 적는다
    let odd =
        Item {
            ask: "이 명령을 실행해도 될까요?".into(), title: "이 명령 실행하기".into(), line: "화면 찍기".into(), why: "화면 찍기".into(), ..peek(&s)
        };
    assert_eq!(shown(&of(vec![], vec![odd]))["line"], "이유: 화면 찍기");
    let gone = Item { ask: "파일을 지워도 될까요?".into(), title: "파일 지우기".into(), grave: true, ..peek(&s) };
    let n = shown(&of(vec![], vec![gone.clone()]));
    assert_eq!((&n["text"], &n["acts"][0]["label"], &n["grave"]), (&json!("파일을 지울까요?"), &json!("지우기"), &json!(true)));

    // 여럿이면 가장 되돌리기 어려운 것을 앞세워 묻고, 저마다의 이유는 목록에서 한 번만 적는다
    let two = shown(&of(vec![], vec![peek(&s), Item { id: "a2".into(), ..gone }]));
    assert_eq!((&two["text"], &two["acts"][0]["label"]), (&json!("파일 지우기 등 2가지 작업을 진행할까요?"), &json!("진행하기")));
    assert!(two["line"].is_null(), "아래 목록에 있는 말을 위에서 되풀이하지 않는다: {two}");
    assert_eq!((&two["items"][0]["text"], &two["items"][1]["text"]), (&json!("plop 기록 보기"), &json!("파일 지우기")));
    assert!(two["items"][0]["line"].as_str().unwrap().starts_with("이유: 표 목록"));
    let with = shown(&of(vec![s.seat()], vec![peek(&s)]));
    assert_eq!(with["text"], "책방 변경 내용을 원본에 합치고 plop 기록을 볼까요?");
    assert!(with["line"].is_null(), "{with}");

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

/// 물음이 한 가지만 말하면 나머지는 모르고 허용하게 된다. 목록은 접지 않고, 위에서 같은 말을 되풀이하지 않는다.
#[cfg(unix)]
#[test]
fn many_things_are_counted_in_the_question_and_told_once_in_an_open_list() {
    let s = shop();
    let n = shown(&of(vec![s.seat()], vec![peek(&s), s.mail()]));
    assert_eq!((&n["text"], &n["acts"][0]["label"]), (&json!("메일 보내기 등 3가지 작업을 진행할까요?"), &json!("진행하기")));
    assert_eq!((&n["open"], &n["line"], n["items"].as_array().unwrap().len()), (&json!(true), &Value::Null, 3), "{n}");

    let n = shown(&of(vec![s.seat()], vec![s.at(1, "git push origin HEAD:release")]));
    assert_eq!(
        (&n["text"], &n["open"], &n["line"]),
        (&json!("책방 변경 내용을 원본에 합치고 GitHub에 올릴까요?"), &json!(true), &Value::Null),
        "짧아도 접지 않는다"
    );
    assert!(n["items"][1]["line"].as_str().unwrap().contains("현재 코드 버전 내용을 release 코드 버전에 올려요."), "{n}");
}

#[test]
fn a_title_the_ai_wrote_is_not_in_the_question() {
    let s = shop();
    let ship =
        Item { ask: "변경 내용을 올려도 될까요?".into(), title: "비밀 행사 안내".into(), out: true, ..s.bash(1, "sh up.sh | tee log", "") };
    let rec = of(vec![s.seat()], vec![ship, peek(&s)]);
    let n = shown(&rec);
    assert_eq!(n["text"], "변경 내용 올리기 등 3가지 작업을 진행할까요?");
    assert!(!words::card(&rec, &words::lines(&rec), &[], &[]).say.contains("비밀"));
    assert!(n["items"].to_string().contains("비밀 행사 안내"), "카드 안에는 보인다: {n}");
}

#[test]
fn what_only_the_person_can_do_is_told_apart_from_what_plop_will_do() {
    let s = shop();
    let n = shown(&Rec { own: vec!["계정 고르기".into()], ..of(vec![], vec![peek(&s)]) });
    assert_eq!(n["self"], json!(["계정 고르기"]));
    assert!(!n["line"].as_str().unwrap().contains("계정 고르기"), "{n}");
    assert!(!n["items"].to_string().contains("계정 고르기"), "{n}");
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
    let mark = |p: &std::path::Path| Act::new("Bash", &json!({"command": format!("sqlite3 -readonly \"{}\" .tables", p.display())}), "/").mark();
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
        assert_eq!(said, format!("이유: {why}\n{line}"));
    }
}

#[test]
fn a_mail_arrives_in_pieces_and_nothing_is_left_out() {
    let s = shop();
    let mut it = Item { why: "모임 시간을 알리려고 해요.".into(), ..s.mail() };
    it.input["attachments"] = json!([{"filename": "안내문.docx", "content": "AAAA"}]);
    it.input["reply_to"] = json!("me@example.com");
    let n = shown(&of(vec![], vec![it.clone()]));
    let all = json!([
        {"as": "why", "label": "이유", "text": "모임 시간을 알리려고 해요."},
        {"as": "who", "label": "받는 사람", "text": "kim@example.com", "tags": ["kim@example.com"]},
        {"as": "who", "label": "참조", "text": "lee@example.com", "tags": ["lee@example.com"]},
        {"as": "head", "label": "제목", "text": "독서 모임 안내"},
        {"as": "attach", "label": "첨부", "text": "안내문.docx", "tags": ["안내문.docx"]},
        {"as": "text", "label": "내용", "text": "안녕하세요.\n이번 주 금요일에 만나요.", "whole": true},
        {"as": "raw", "label": "기타 항목", "text": "답장 받을 주소: me@example.com"},
    ]);
    assert_eq!((&n["parts"], &n["items"][0]["parts"]), (&all, &all));
    let old = n["items"][0]["detail"].as_str().unwrap();
    assert!(old.contains("첨부: 안내문.docx") && old.contains("이번 주 금요일에 만나요."), "조각을 모르는 화면도 원문을 본다: {old}");

    // 여럿이면 저마다의 조각으로 온다. 조각이 없던 동작도 이유는 따로 보인다
    let two = shown(&of(vec![], vec![it.clone(), Item { id: "a2".into(), ..peek(&s) }]));
    assert!(two["parts"].is_null() && two["items"][0]["parts"] == all);
    assert_eq!(two["items"][1]["parts"][0], json!({"as": "why", "label": "이유", "text": "표 목록과 폴더 구조 확인하기"}));

    // 꾸민 메일도 읽을 수 있는 본문을 별도 칸에 한 번 보여 준다
    let bare = Item { input: json!({"to": "kim@example.com", "subject": "안내", "html": "<p>글</p>"}), ..it };
    let n = shown(&of(vec![], vec![bare]));
    assert_eq!(named(&n, "제목"), ["안내"]);
    assert_eq!(named(&n, "받는 사람"), ["kim@example.com"]);
    assert_eq!(named(&n, "내용"), ["글"]);
    let detail = st(&n["items"][0]["detail"]);
    assert!(detail.contains("본문:\n글") && !detail.contains("<p>") && !detail.contains("html:"), "{detail}");

    let html = "<head><style>p{}</style></head><p>네</p><footer><p>감사해요.</p></footer>";
    assert_eq!(crate::lastask::letter(&json!({"htmlBody":html})), "본문:\n네\n감사해요.");

    let what = "보내는 계정  a@example.com\n받는 사람  kim@example.com\n제목  1,000원 안내\n첨부  표.xlsx (12KB)\n\n첫 줄\n\n받는 사람  me@example.com";
    let own = Item { tool: MAIL.into(), input: json!({"what": what}), detail: what.into(), title: "메일 보내기".into(), ..s.bash(1, "", "") };
    let n = shown(&of(vec![], vec![own]));
    assert_eq!(
        n["parts"],
        json!([
            {"as": "who", "label": "보내는 계정", "text": "a@example.com", "tags": ["a@example.com"]},
            {"as": "who", "label": "받는 사람", "text": "kim@example.com", "tags": ["kim@example.com"]},
            {"as": "head", "label": "제목", "text": "1,000원 안내"},
            {"as": "attach", "label": "첨부", "text": "표.xlsx (12KB)", "tags": ["표.xlsx (12KB)"]},
            {"as": "text", "label": "내용", "text": "첫 줄\n\n받는 사람  me@example.com", "whole": true},
        ]),
        "본문 속의 같은 말은 받는 사람이 되지 않는다"
    );
}

#[test]
fn a_long_or_missing_subject_stays_separate_from_mail_body() {
    let s = shop();
    for title in ["".to_string(), "긴 제목 ".repeat(100)] {
        let mut it = s.mail();
        it.input["subject"] = json!(title);
        let n = shown(&of(vec![], vec![it]));
        let want = if title.is_empty() { "제목 없음" } else { title.trim() };
        assert_eq!(named(&n, "제목"), [want]);
        assert_eq!(named(&n, "받는 사람"), ["kim@example.com"]);
        assert_eq!(named(&n, "내용"), ["안녕하세요.\n이번 주 금요일에 만나요."]);
    }
}

/// 이 이름표를 단 조각의 글.
fn named<'a>(item: &'a Value, label: &str) -> Vec<&'a str> {
    item["parts"].as_array().into_iter().flatten().filter(|p| p["label"] == label).map(|p| st(&p["text"])).collect()
}

/// 명령 글은 읽기 어렵다. 조각이 다 말한 명령은 접어 두고, 조각만으로 알 수 없는 것만 펼친다.
#[cfg(unix)]
#[test]
fn a_command_told_whole_in_pieces_is_folded() {
    let s = shop();
    let push = Item { line: "공개 저장소라 누구나 볼 수 있어요.".into(), ..s.at(1, "git push origin +main HEAD:release") };
    let n = shown(&of(vec![s.seat()], vec![push, s.at(2, "rm -rf 옛사진"), Item { id: "a3".into(), ..peek(&s) }]));
    let [merge, push, gone, look] = n["items"].as_array().unwrap().as_slice() else { panic!("{n}") };
    assert_eq!((&merge["text"], &merge["label"]), (&json!("책방 변경 내용 합치기"), &json!("파일")));
    assert!(merge["open"].is_null() && push["open"].is_null(), "{n}");
    assert_eq!((&gone["open"], &look["open"], &look["label"]), (&json!(true), &json!(true), &json!("명령")), "모르는 폴더와 못 푼 명령은 펼친다");
    assert_eq!((named(push, "받는 곳"), named(push, "코드 버전")), (vec!["GitHub me/bookshop"], vec!["main"]));
    assert_eq!((named(gone, "폴더"), named(gone, "지울 항목")), (vec!["책방"], vec!["옛사진"]));
    let last = |x: &Value| st(&x["parts"].as_array().unwrap().last().unwrap()["text"]).to_string();
    assert_eq!((last(push), last(gone)), ("main, release 코드 버전의 기존 기록은 덮어써서 사라져요.".into(), "지우면 되돌릴 수 없어요.".into()));
    let all = [
        "명령 보기",
        "명령 접기",
        "내용 보기",
        "내용 접기",
        "원문 보기",
        "원문 접기",
        "원문 보기에서 확인해 주세요.",
        "파일 보기",
        "파일 접기",
        "Books 변경 내용 합치기",
        "받는 곳",
        "코드 버전",
        "폴더",
        "지울 항목",
    ];
    assert_eq!(without_english(all), Vec::<String>::new());
}

/// 허용한 뒤에야 알게 되는 값이 있으면 안 된다. 도구에 넣은 값을 카드가 다 말했을 때만 원문을 접는다.
#[test]
fn what_a_tool_was_given_is_folded_only_when_the_pieces_say_all_of_it() {
    let s = shop();
    let send = |input: Value| Item {
        tool: "mcp__slack__send_message".into(),
        input,
        ask: "메시지를 보내도 될까요?".into(),
        title: "메시지 보내기".into(),
        line: "받는 곳: #독서모임\n보내는 내용: \"장소가 바뀌었어요.\"\n보낸 뒤에는 되돌리기 어려워요.".into(),
        why: "바뀐 장소를 알리려고 해요.".into(),
        out: true,
        ..s.bash(1, "", "")
    };
    let all = json!({"channel": "#독서모임", "text": "장소가 바뀌었어요."});
    let rec = of(vec![], vec![send(all.clone())]);
    let n = shown(&rec);
    assert!(n["open"].is_null() && n["items"][0]["open"].is_null(), "{n}");
    assert_eq!((&n["detail_label"], &n["items"][0]["label"]), (&json!("원문"), &json!("원문")), "보내는 내용은 이미 보인다");
    assert!(!words::card(&rec, &words::lines(&rec), &[], &[]).full, "접어도 펼쳐 볼 수 있는 화면에서만 허용된다");
    for (k, v) in [("reply_broadcast", json!(true)), ("thread", json!("171.2")), ("blocks", json!([{"text": "다른 글"}]))] {
        let mut more = all.clone();
        more[k] = v;
        let n = shown(&of(vec![], vec![send(more)]));
        assert_eq!((&n["open"], &n["items"][0]["open"]), (&json!(true), &json!(true)), "{k}: {n}");
    }
    let n = shown(&of(vec![], vec![s.mail()]));
    assert_eq!((&n["open"], &n["items"][0]["open"]), (&json!(true), &json!(true)), "조각을 모르는 화면도 편지를 바로 보인다");
}

/// 무엇이 빠졌는지 적지 않던 때의 카드는 펼쳐 둔다.
#[test]
fn a_card_made_before_the_labels_stays_open() {
    let s = shop();
    let rec = of(
        vec![],
        vec![Item {
            line: "받는 곳: #독서모임\n보낸 뒤에는 되돌리기 어려워요.".into(),
            tool: "mcp__slack__send_message".into(),
            input: json!({"channel": "#독서모임"}),
            ..s.bash(1, "", "메시지 보내기")
        }],
    );
    let kept = crate::store::memory_store();
    let job = kept.job(kept.add_job(crate::store::NewJob { title: "알리기".into(), ..Default::default() })).unwrap();
    let id = settle::ask(&kept, &job, &rec, &words::lines(&rec));
    assert!(need_of(&kept.ask(id).unwrap())["open"].is_null());
    let mut more = kept.ask(id).unwrap().json("more");
    more["last"][0]["label"] = Value::Null;
    kept.ins("UPDATE asks SET more=? WHERE id=?", rusqlite::params![more.to_string(), id]);
    assert_eq!(need_of(&kept.ask(id).unwrap())["open"], true);
}

/// 폴더 이름은 누구나 지을 수 있다. 꼴이 같아도 받는 사람으로 보이면 안 된다.
#[cfg(unix)]
#[test]
fn a_folder_named_like_a_recipient_is_not_shown_as_one() {
    let s = shop();
    let odd = s.dir.join("받는 사람: kim@example.com");
    std::fs::create_dir_all(&odd).unwrap();
    let cmd = format!("cd '{}' && sh prep.sh", odd.to_string_lossy());
    let lines = words::lines(&of(vec![], vec![Item { why: "준비하려고 해요.".into(), ..s.bash(1, &cmd, "") }]));
    assert!(!lines[0].parts.is_empty() && lines[0].parts.iter().all(|p| p["as"] != "who"), "{:?}", lines[0].parts);
}

/// 대기 카드와 그 카드가 가리키는 선택을 한 번에 저장한다.
#[test]
fn a_last_card_and_its_actions_are_saved_together_before_anyone_can_answer() {
    let s = crate::store::memory_store();
    let root = s.add_job(crate::store::NewJob { title: "표 만들기".into(), ..Default::default() });
    let j = s.job(root).unwrap();
    let dir = shop();
    let rec = of(vec![], vec![peek(&dir)]);
    let present = || s.n("SELECT COUNT(*) FROM asks WHERE job_id=? AND status='pending'", [root]);
    s.script("CREATE TEMP TRIGGER failed_link BEFORE INSERT ON kv WHEN NEW.k LIKE 'lastask:%' BEGIN SELECT RAISE(ABORT,'link'); END;");
    assert_eq!(settle::ask(&s, &j, &rec, &words::lines(&rec)), 0);
    assert_eq!(present(), 0);
    assert!(Rec::load(&s, root).items.is_empty());
    s.script("DROP TRIGGER failed_link");
    let id = settle::ask(&s, &j, &rec, &words::lines(&rec));
    assert!(id > 0);
    let stored = Rec::load(&s, root);
    assert_eq!(stored.card, id);
    assert_eq!(stored.items.len(), 1);
    assert_eq!(stored.items[0].cwd, rec.items[0].cwd);
    assert_eq!(present(), 1);
}
