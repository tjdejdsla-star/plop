//! 쉬운 말의 표. 저장소와 GitHub 에는 묻지 않는다.
use super::super::tests::{unix, windows};
use super::*;

mod accuracy;
mod more;
mod review;

fn card(g: &Ground, kind: Kind, tool: &str, input: Value, said: &str, doing: &str) -> Plain {
    make(&Scene { app: None, g, kind, cwd: &g.work.show, say: said, doing }, tool, &input).unwrap_or_else(|| panic!("{input}: 말이 없어요"))
}

fn say(g: &Ground, kind: Kind, tool: &str, input: Value, said: &str) -> (String, String, bool) {
    let p = card(g, kind, tool, input, said, "");
    (p.text, p.line, p.out)
}

fn cmd(kind: Kind, cmd: &str) -> (String, String, bool) {
    say(&unix(), kind, "Bash", json!({"command": cmd}), "")
}

fn english<'a>(said: impl IntoIterator<Item = &'a str>) {
    assert_eq!(crate::testing::without_english(said), Vec::<String>::new());
}

fn same(rows: &[(Kind, &str, &str, &str, bool)]) {
    english(rows.iter().flat_map(|(_, _, text, line, _)| [*text, *line]));
    let bad: Vec<String> = rows
        .iter()
        .filter_map(|(k, c, text, line, out)| {
            let got = cmd(*k, c);
            (got != (text.to_string(), line.to_string(), *out)).then(|| format!("{c}\n    {got:?}"))
        })
        .collect();
    assert!(bad.is_empty(), "\n{}", bad.join("\n"));
}

#[test]
fn commands_become_questions() {
    use Kind::*;
    same(&[
        (Tweak, "killall Preview", "프로그램을 꺼도 될까요?", "끌 프로그램: Preview\n저장하지 않은 것은 사라질 수 있어요.", false),
        (Install, "brew install imagemagick", "프로그램을 설치해도 될까요?", "설치할 프로그램: imagemagick\n나중에 지울 수 있어요.", false),
        (Install, "npm install", "필요한 프로그램을 설치해도 될까요?", "이 프로젝트에 필요한 프로그램들이에요.", false),
        (Delete, "rm -rf build dist", "파일을 지워도 될까요?", "지울 항목: build, dist\n지운 것은 되돌릴 수 없어요.", false),
        (
            Send,
            "gh pr create --title Update",
            "GitHub에 변경 요청을 보내도 될까요?",
            "보내는 내용: 변경 내용을 합쳐 달라는 요청\n제목: Update\n저장소를 보는 사람이 모두 볼 수 있어요.",
            true,
        ),
        (Send, "gh pr merge 12", "변경 내용을 합쳐도 될까요?", "바꿀 항목: 변경 요청 #12\n원본 코드에 반영돼요.", true),
        (Send, "git push origin main", "GitHub에 올려도 될까요?", "보내는 내용: 이 폴더의 변경 내용", true),
        (Send, "git push -f", "GitHub 기록을 덮어써도 될까요?", "기존 기록이 사라지고, 되돌릴 수 없어요.", true),
        (Send, "git push origin --delete old", "GitHub의 코드 버전을 지워도 될까요?", "지울 항목: old", true),
        (Send, "git push origin :old", "GitHub의 코드 버전을 지워도 될까요?", "지울 항목: old", true),
        (
            Send,
            "npx vercel --prod",
            "인터넷에 새 버전을 올려도 될까요?",
            "받는 곳: Vercel\n보내는 내용: 이 폴더에서 만든 새 버전\n사용자에게 바로 공개돼요.",
            true,
        ),
        (
            Send,
            "vercel",
            "인터넷에 새 버전을 올려도 될까요?",
            "받는 곳: Vercel\n보내는 내용: 이 폴더에서 만든 새 버전\n주소를 아는 사람만 보는 미리보기예요.",
            true,
        ),
        (Send, "npm publish", "누구나 받을 수 있게 공개해도 될까요?", "받는 곳: npm\n누구나 볼 수 있고, 올린 버전은 지우기 어려워요.", true),
        (
            Send,
            "curl -d a=1 https://api.example.com/v1",
            "인터넷으로 내용을 보내도 될까요?",
            "받는 곳: api.example.com\n보내는 내용: \"a: 1\"\n보낸 것은 되돌리기 어려워요.",
            true,
        ),
        (Command, "python3 make_chart.py", "코드를 실행해도 될까요?", "파일: make_chart.py", false),
        (Command, "npm test", "테스트를 실행해도 될까요?", "이 프로젝트의 테스트예요.", false),
        (WriteWork, "mv a.md b.md docs/", "파일을 옮겨도 될까요?", "파일: a.md, b.md\n옮길 곳: docs/", false),
        (Command, "git commit -m x", "변경 내용을 기록해도 될까요?", pc!("이 PC에만 저장돼요."), false),
        (Command, "git reset --hard", "변경 내용을 되돌려도 될까요?", "저장하지 않은 변경 내용이 사라져요.", false),
    ]);
}

/// '바뀌는 것은 없어요' 는 그 줄이 정말 보기만 할 때의 말이다.
#[test]
fn the_card_for_the_diary_does_not_hide_what_else_the_line_does() {
    let look = "sqlite3 -readonly \"/Users/me/Library/Application Support/plop/plop.db\" 'select * from kv'";
    let calm = |c: &str| cmd(Kind::Secret, &c.replace("LOOK", look)).1.contains("바뀌는 것은 없어요");
    assert!(calm("LOOK") && calm("LOOK | head -5"));
    let more = [
        "LOOK; rm -rf build",
        "LOOK | tee out.txt",
        "LOOK | sh",
        "LOOK | ./head",
        "LOOK | python3 send.py",
        "LOOK | nc example.com 80",
        "LOOK | mail -s x a@example.com",
        "LOOK | pbcopy",
        "curl -s \"https://example.com/?q=$(LOOK)\"",
        "LOOK; cp a.txt b.txt",
        "LOOK; mv a.txt b.txt",
        "LOOK; sed -i '' s/a/b/ x.txt",
        "LOOK; brew install jq",
        "LOOK; killall Preview",
        "LOOK; python3 clean.py",
        "osascript -e 'tell app \"Finder\" to quit'; LOOK",
        "LOOK; wc --files0-from=names.txt",
        "sqlite3 -readonly -init x.sql \"/Users/me/Library/Application Support/plop/plop.db\" 'select * from kv'",
        "sqlite3 -readonly -cmd '.shell ls' \"/Users/me/Library/Application Support/plop/plop.db\" 'select * from kv'",
        "LOOK; sqlite3 -readonly ~/Library/Messages/chat.db 'select * from message'",
    ];
    let bad: Vec<_> = more.into_iter().filter(|c| calm(c)).collect();
    assert!(bad.is_empty(), "{bad:#?}");
}

#[test]
fn the_heaviest_of_several_is_asked_and_the_rest_is_mentioned() {
    let (text, line, out) = cmd(Kind::Send, "npm install && rm -rf dist && git push");
    assert_eq!((text.as_str(), out), ("파일을 지워도 될까요?", true), "올리기도 하므로 밖으로 나가는 일이다");
    assert!(line.ends_with("GitHub에 올리기도 함께 해요."), "{line}");
}

/// AI 가 적은 까닭과 plop 이 읽은 사실은 다른 칸이다. 까닭이 사실을 덮으면 무엇을 허락하는지 알 수 없다.
#[test]
fn the_reason_never_replaces_what_we_read() {
    let g = unix();
    let ask = |kind, c: &str, said: &str, doing: &str| card(&g, kind, "Bash", json!({"command": c}), said, doing);
    let push = ask(Kind::Send, "git push", "아무것도 안 해요", "");
    assert_eq!((push.why.as_str(), push.line.as_str()), ("아무것도 안 해요.", "보내는 내용: 이 폴더의 변경 내용"));
    let tool = ask(Kind::Command, "python3 tool.py", "매출 그래프를 그리려고", "");
    assert_eq!((tool.why.as_str(), tool.line.as_str()), ("매출 그래프를 그리려고 해요.", "파일: tool.py"));
    let odd = ask(Kind::Unclear, "$X", "값을 봐요", "");
    assert_eq!((odd.text.as_str(), odd.line.as_str()), ("이 명령을 실행해도 될까요?", "plop이 내용을 모두 확인하지 못한 명령이에요."));
    // 누구나 아는 한마디는 까닭이 있으면 뺀다
    assert_eq!(ask(Kind::Command, "npm test", "고친 것이 맞는지 보려고", "").line, "");
    // 설명이 없거나 한국어 화면에 영어로 적었으면 지금 하는 단계로 대신한다
    let now = "'초안 쓰기' 단계에서 요청했어요.";
    for said in ["", "Push the branch"] {
        assert_eq!(ask(Kind::Send, "git push", said, now).why, now, "{said}");
    }
    assert_eq!(ask(Kind::Send, "git push", "고친 것을 나누려고", now).why, "고친 것을 나누려고 해요.");
}

#[test]
fn a_job_tells_what_it_is_doing() {
    let job = |v: Value| Row(v.as_object().unwrap().clone());
    let plan = json!([{"t": "자료 모으기", "s": "d"}, {"t": "'Menu' v2", "s": "c"}, {"t": "다듬기", "s": "w"}]);
    let step = doing(Some(&job(json!({"title": "안내문 만들기", "plan": plan}))));
    let title = doing(Some(&job(json!({"title": "Shop flyer", "plan": []}))));
    assert_eq!((step.as_str(), title.as_str()), ("'’Menu’ v2' 단계에서 요청했어요.", "'Shop flyer' 작업 중에 요청했어요."));
    assert_eq!((doing(None), doing(Some(&job(json!({}))))), (String::new(), String::new()));
    // 끝난 뒤에 보는 카드에서는 하는 중이라고 하지 않는다
    let done = job(json!({"title": "안내문 만들기", "plan": plan}));
    let later = meant("", &done);
    assert_eq!((later.as_str(), meant("표를 살펴보려고", &done).as_str()), ("'’Menu’ v2' 단계에서 하려던 일이에요.", "표를 살펴보려고 해요."));
    assert_eq!(meant("", &job(json!({"title": "안내문 만들기"}))), "");
    english([step.as_str(), title.as_str(), &later, &rows(&[("이유", &step)], ""), &rows(&[("이유", &title)], ""), &rows(&[("이유", &later)], "")]);
}

/// 어디로 무엇이 가는지는 명령에서 읽고, 비밀번호와 키는 카드에 옮기지 않는다.
#[test]
fn a_sending_card_names_where_and_what() {
    let line = |c: &str| cmd(Kind::Send, c).1.replace("\n보낸 것은 되돌리기 어려워요.", "");
    let bad: Vec<String> = [
        ("curl -F 'photo=@사진/menu.jpg' -F count=20 https://up.example.com/orders", "up.example.com", "menu.jpg, 수량: 20"),
        ("curl -d 'text=Hi' https://a.example.com --url https://b.example.com", "a.example.com, b.example.com", "\"Hi\""),
        ("curl --data-binary @report.json https://up.example.com", "up.example.com", "report.json"),
        ("curl -T a.zip https://up.example.com/a.zip", "up.example.com", "a.zip"),
        ("curl --data-raw '@me' https://up.example.com", "up.example.com", "\"@me\""),
        ("curl --data-urlencode 'q@memo.txt' https://up.example.com", "up.example.com", "memo.txt"),
        ("curl -X POST https://up.example.com/go", "up.example.com", "내용 없이 요청만"),
        ("curl -X DELETE https://up.example.com/3", "up.example.com", "삭제 요청"),
        ("curl -H 'Authorization: Bearer hunter2' -d pw=hunter2 https://up.example.com", "up.example.com", "로그인 정보"),
        ("curl -u me:password -d a=1 https://up.example.com", "up.example.com", "\"a: 1\", 로그인 정보"),
        ("curl -K send.conf https://up.example.com", "up.example.com", "명령만 봐서는 알 수 없어요"),
        ("cat memo.txt | curl -d @- https://up.example.com", "up.example.com", "실행할 때 정해지는 내용"),
        ("curl -d @- https://up.example.com < memo.txt", "up.example.com", "memo.txt"),
        ("curl -d \"$BODY\" https://up.example.com", "up.example.com", "실행할 때 정해지는 내용"),
        ("curl -d a=1 \"$URL\"", "명령만 봐서는 알 수 없어요", "\"a: 1\""),
        ("wget --post-file=memo.txt https://up.example.com", "up.example.com", "memo.txt"),
        (r#"curl -d '{"text":"Closed tomorrow","max_tokens":20}' https://up.example.com"#, "up.example.com", "\"Closed tomorrow\", 답변 길이 제한: 20"),
        (r#"curl -d '{"user":"kim","password":"1234"}' https://up.example.com"#, "up.example.com", "로그인 정보"),
        ("http POST https://up.example.com name=kim photo@a.jpg", "up.example.com", "a.jpg, 이름: kim"),
    ]
    .into_iter()
    .filter_map(|(c, to, what)| {
        let (want, got) = (format!("받는 곳: {to}\n보내는 내용: {what}"), line(c));
        english([got.as_str()]);
        (got != want).then(|| format!("{c}\n    {got:?}"))
    })
    .collect();
    assert!(bad.is_empty(), "\n{}", bad.join("\n"));
}

#[test]
fn each_upload_keeps_its_recipient_and_contents_together() {
    let first = "curl -T menu.jpg https://a.example.com";
    let both = format!("{first} && curl -T order.txt https://b.example.com");
    let line = cmd(Kind::Send, &both).1;
    assert_eq!(line, "받는 곳: a.example.com\n보내는 내용: menu.jpg\n받는 곳: b.example.com\n보내는 내용: order.txt\n보낸 것은 되돌리기 어려워요.");
    let many = cmd(Kind::Send, &format!("{both}; {both}")).1;
    assert!(many.contains("그 밖에 1건을 더 보내요."), "{many}");
    english([many.as_str()]);
    let mixed = cmd(Kind::Delete, &format!("{first} && rm -rf dist"));
    assert_eq!(mixed.0, "파일을 지워도 될까요?");
    assert!(mixed.1.contains("받는 곳: a.example.com\n보내는 내용: menu.jpg"), "{}", mixed.1);
}

/// 가져올 파일을 보낸다고 하지 않는다.
#[test]
fn copying_between_computers_says_which_way() {
    let ask = |c: &str| cmd(Kind::Send, c);
    let gone = "보낸 것은 되돌리기 어려워요.";
    for (c, line) in [
        ("scp -r 누리집 shop@203.0.113.7:/srv/www", format!("받는 곳: 203.0.113.7\n보내는 내용: 누리집\n{gone}")),
        ("scp -i ~/.ssh/shop -P 2222 a.md icon@2x.png shop.example.com:/srv", format!("받는 곳: shop.example.com\n보내는 내용: a.md, icon@2x.png\n{gone}")),
        ("rsync -avze 'ssh -p 22' --exclude .git site/ me@shop.example.com:/srv", format!("받는 곳: shop.example.com\n보내는 내용: site\n{gone}")),
        ("rsync -av --delete site/ me@shop.example.com:/srv", "받는 곳: shop.example.com · /srv\n보내는 내용: site\n받는 곳에만 있던 파일은 지워져요.".into()),
    ] {
        assert_eq!(ask(c), ("다른 컴퓨터로 보내도 될까요?".into(), line.clone(), true), "{c}");
        english([line.as_str()]);
    }
    let back = ask("scp me@shop.example.com:/srv/list.csv .");
    assert_eq!(back, ("다른 컴퓨터에서 파일을 가져와도 될까요?".into(), "가져올 곳: shop.example.com\n가져올 파일: list.csv".into(), true));
    english([back.0.as_str(), back.1.as_str()]);
}

/// 어디로 가는지 못 읽은 명령은 글에 적힌 주소라도 보여 준다. 이 컴퓨터 안의 주소는 뺀다.
#[test]
fn an_unread_sender_still_shows_the_address_it_carries() {
    let c = "python3 -c \"import requests; requests.post('https://hooks.example.com/x'); requests.get('http://127.0.0.1:8000')\"";
    let (text, line, out) = cmd(Kind::Send, c);
    assert_eq!((text.as_str(), out), ("인터넷을 쓰는 명령을 실행해도 될까요?", true));
    assert_eq!(line, "명령에 적힌 주소: hooks.example.com\n내용이 외부로 전송될 수 있어요.");
    english([line.as_str()]);
}

#[test]
fn a_secret_file_is_named() {
    let (text, line, _) = cmd(Kind::Secret, "cat projects/shop/.env.local");
    assert_eq!((text.as_str(), line.as_str()), ("비밀번호가 든 파일에 접근해도 될까요?", "파일: .env.local\n키나 비밀번호가 AI에게 보일 수 있어요."));
}

/// 이름만 비슷한 코드 파일이나 찾는 낱말을 비밀번호가 든 파일이라고 하지 않는다. 진짜 파일이 함께 있으면 그것을 적는다.
#[test]
fn a_file_only_named_like_a_secret_is_not_called_one() {
    let seen = "키나 비밀번호가 AI에게 보일 수 있어요.";
    for (c, text, line) in [
        ("grep -n title app/HubSecrets.swift", "비밀번호 관련 파일에 접근해도 될까요?", format!("파일: HubSecrets.swift\n{seen}")),
        ("grep -rn token src", "비밀번호 관련 명령을 실행해도 될까요?", seen.to_string()),
        ("grep x app/HubSecrets.swift .env", "비밀번호가 든 파일에 접근해도 될까요?", format!("파일: .env\n{seen}")),
        ("cat ~/.aws/credentials", "비밀번호가 든 파일에 접근해도 될까요?", format!("파일: credentials\n{seen}")),
    ] {
        assert_eq!(cmd(Kind::Secret, c), (text.into(), line, false), "{c}");
    }
}

/// 명령이 아니라 파일 도구로 열거나 고칠 때도 같다.
#[test]
fn reading_and_editing_tell_a_code_file_from_a_key_file() {
    let g = unix();
    let ask = |tool: &str, path: &str| say(&g, Kind::Secret, tool, json!({"file_path": path}), "");
    for (tool, path, text, line) in [
        ("Read", "app/HubSecrets.swift", "비밀번호 관련 파일을 봐도 될까요?", "파일: HubSecrets.swift\n키나 비밀번호가 AI에게 보일 수 있어요."),
        ("Read", "shop/.env.local", "비밀번호가 든 파일을 봐도 될까요?", "파일: .env.local\n키나 비밀번호가 AI에게 보여요."),
        ("Edit", "server/token.py", "비밀번호 관련 파일을 고쳐도 될까요?", "파일: token.py\n키나 비밀번호를 다루는 내용이 바뀔 수 있어요."),
        ("Write", "docs/password.md", "비밀번호 관련 파일을 고쳐도 될까요?", "파일: password.md\n키나 비밀번호를 다루는 내용이 바뀔 수 있어요."),
        ("Edit", "shop/.env.local", "비밀번호가 든 파일을 고쳐도 될까요?", "파일: .env.local\n키나 비밀번호가 바뀔 수 있어요."),
    ] {
        assert_eq!(ask(tool, path), (text.into(), line.into(), false), "{tool} {path}");
        english([text, line]);
    }
}

/// 짧은 글은 그대로, 긴 글은 앞부분만 보인다. 묶어 적은 글은 사람에게 하는 말부터 편다.
#[test]
fn a_message_shows_its_own_words() {
    for (text, want) in [
        (" 내일은\n쉬어요 ", "\"내일은 쉬어요\""),
        (r#"{"text":"내일은 쉬어요"}"#, "\"내일은 쉬어요\""),
        (r#"{"model":"m","messages":[{"role":"user","content":"안녕"}]}"#, "\"안녕\", 모델: m, 역할: user"),
        ("room=3&text=%EC%95%88%EB%85%95", "\"안녕, room: 3\""),
        ("값은 a=1 이에요 & 끝", "\"값은 a=1 이에요 & 끝\""),
        ("[\"사과\", 2]", "\"사과, 2\""),
        ("api_key=abcabcabcabc", "\"api_key: [가림]\""),
        (" ", ""),
        (
            "가을 메뉴 이름을 세 개만 골라 줘. 지금 있는 이름과 겹치지 않고 손님이 한 번에 알아들을 말로 부탁해.",
            "\"가을 메뉴 이름을 세 개만 골라 줘. 지금 있는 이름과 겹치지 않고 손님이 한 번에…\" (모두 59자)",
        ),
    ] {
        assert_eq!(letter(&[text]), want, "{text}");
    }
    let long = letter(&["Pick three names for the autumn menu that do not repeat the ones we have"]);
    english([rows(&[("이유", "To name the autumn menu."), ("받는 곳", "Google Gemini"), ("보내는 내용", &long)], "보낸 것은 되돌리기 어려워요.").as_str()]);
}

/// 숨겨서 함께 보내는 사람도 카드에 적고, 다 적지 못한 글은 펼쳐서 끝까지 읽는다.
#[test]
fn a_mail_names_everyone_and_opens_in_full() {
    let mail =
        json!({"to": "a@example.com", "cc": "b@example.com", "bcc": ["c@example.com"], "subject": "Hours", "body": "Closed tomorrow.\n\nSee you Friday."});
    let line = say(&unix(), Kind::Outbox, "mcp__gmail__send_message", mail.clone(), "").1;
    let to = "받는 사람: a@example.com\n참조: b@example.com\n숨은 참조: c@example.com\n제목: Hours\n";
    assert_eq!(line, format!("{to}내용: \"Closed tomorrow. See you Friday.\"\n보낸 것은 되돌릴 수 없어요."));
    let all = whole("mcp__gmail__send_message", &mail);
    assert_eq!(all, format!("{to}본문:\nClosed tomorrow.\n\nSee you Friday."));
    english([line.as_str(), all.as_str()]);
    let untitled = json!({"to": "a@example.com", "body": "제목: 본문에만 있는 말"});
    let line = say(&unix(), Kind::Outbox, "mcp__gmail__send_message", untitled.clone(), "").1;
    assert!(line.contains("\n제목: 제목 없음\n내용: \"제목: 본문에만 있는 말\""), "{line}");
    let reply = say(&unix(), Kind::Outbox, "mcp__gmail__reply", untitled, "").1;
    assert!(!reply.contains("제목 없음"), "답장은 원래 제목을 알 수 없다");
    let chat = |text: &str| whole("mcp__slack__send_message", &json!({"channel": "#shop", "text": text}));
    let long = "내일은 쉬어요. ".repeat(9);
    assert_eq!((chat("내일은 쉬어요."), chat(&long)), (String::new(), long));
}

/// 꾸밈 표시로 적은 메일은 읽는 글만 보인다. 꺾쇠를 쓴 보통 글은 그대로 둔다.
#[test]
fn a_marked_up_mail_shows_the_words_a_person_reads() {
    let text = |key: &str, body: &str| {
        let line = say(&unix(), Kind::Outbox, "mcp__gmail__send_message", json!({"to": "a@example.com", key: body}), "").1;
        line.lines().find_map(|l| l.strip_prefix("내용: ").map(String::from)).unwrap_or_default()
    };
    let page = "<html><style>p { color: red }</style><body><p>내일은 쉬어요.</p><p>금요일에 봬요 &amp; 고마워요.</p></body></html>";
    assert_eq!(text("htmlBody", page), "\"내일은 쉬어요. 금요일에 봬요 & 고마워요.\"");
    assert_eq!(text("body", "내일은 쉬어요.<br><br>금요일에 봬요."), "\"내일은 쉬어요. 금요일에 봬요.\"");
    assert_eq!(text("body", "문의: 가게 <shop@example.com>"), "\"문의: 가게 <shop@example.com>\"");
    assert_eq!(text("body", "count=20"), "\"count=20\"");
    let long = format!("{}? 다음 문장이 있어요.", "하나 둘 셋 ".repeat(6));
    assert!(text("body", &long).contains("?…\" (모두 "));
}

/// 제가 만든 임시 파일을 치우는 것보다 정말 하는 일을 묻는다.
#[test]
fn clearing_its_own_scratch_file_is_not_the_question() {
    let c = "F=$(mktemp); curl -s -A 'Mozilla/5.0 (a.b)' -H 'Accept: x/y.z' -d a=1 https://data.example.com/list -o \"$F\"; rm -f \"$F\"";
    assert_eq!(
        cmd(Kind::Send, c),
        ("인터넷으로 내용을 보내도 될까요?".into(), "받는 곳: data.example.com\n보내는 내용: \"a: 1\"\n보낸 것은 되돌리기 어려워요.".into(), true)
    );
    let (text, line, _) = cmd(Kind::Delete, "F=$(mktemp); cat a.md > \"$F\"; rm \"$F\"");
    assert_eq!((text.as_str(), line.as_str()), ("임시 파일을 지워도 될까요?", "이 명령이 방금 만든 파일이에요."));
    assert_eq!(cmd(Kind::Delete, "F=$(mktemp); rm \"$F\" a.md").0, "파일을 지워도 될까요?");
    english([text.as_str(), line.as_str()]);
}

/// 보내는지 알 수 없으면 보낸다고 단정하지 않고, 앱을 다루는 카드는 까닭도 적는다.
#[test]
fn a_card_does_not_claim_more_than_we_read() {
    let g = unix();
    let ask = |k, c: &str, why: &str| card(&g, k, "Bash", json!({"command": c}), why, "");
    let check = ask(Kind::Send, "python3 check.py", "주소가 열리는지 확인하려고요.");
    assert_eq!((check.text.as_str(), check.out), ("인터넷을 쓰는 명령을 실행해도 될까요?", true));
    assert_eq!((check.why.as_str(), check.line.as_str()), ("주소가 열리는지 확인하려고 해요.", "내용이 외부로 전송될 수 있어요."));
    assert_eq!(ask(Kind::Send, "nc example.com 80", "").text, "외부로 전송해도 될까요?");
    assert_eq!(ask(Kind::Outbox, "python3 mail.py", "").text, "메일이나 메시지 관련 명령을 실행해도 될까요?");
    let mail = r#"osascript -e 'tell application "Mail" to get subject of messages of inbox'"#;
    let mail = ask(Kind::Command, mail, "문의 메일 제목을 찾아보려고");
    assert_eq!((mail.why.as_str(), mail.line.as_str()), ("문의 메일 제목을 찾아보려고 해요.", "앱: Mail"));
    let read = ask(Kind::Web, "curl -f -A 'Mozilla/5.0' -w '%{http_code}' https://example.com/a", "");
    assert_eq!((read.text.as_str(), read.line.as_str()), ("웹 페이지를 읽어도 될까요?", "사이트: example.com\n보내는 내용은 없어요."));
    english([mail.line.as_str(), "내용이 외부로 전송될 수 있어요.", "다른 사람에게 전송될 수 있어요."]);
}

#[test]
fn windows_commands_read_the_same() {
    let g = windows();
    let ps = |k, c: &str| say(&g, k, "PowerShell", json!({"command": c}), "");
    assert_eq!(ps(Kind::Delete, r"Remove-Item -Recurse .\build").1, "지울 항목: build\n지운 것은 되돌릴 수 없어요.");
    assert_eq!(ps(Kind::Tweak, "Stop-Process -Name notepad").1, "끌 프로그램: notepad\n저장하지 않은 것은 사라질 수 있어요.");
    assert_eq!(ps(Kind::Tweak, "Stop-Process -Id 4200").1, "끌 프로그램: notepad.exe\n저장하지 않은 것은 사라질 수 있어요.");
    assert_eq!(ps(Kind::Install, "winget install ffmpeg").1, "설치할 프로그램: ffmpeg\n나중에 지울 수 있어요.");
    for c in ["Move-Item a.md 자료", "Move-Item -Path a.md -Destination 자료", "Move-Item a.md -Destination 자료"] {
        assert_eq!(ps(Kind::WriteWork, c).1, "파일: a.md\n옮길 곳: 자료", "{c}");
    }
}

#[test]
fn files_and_linked_tools_speak_plainly() {
    let g = unix();
    let edit = say(&g, Kind::WriteOut, "Edit", json!({"file_path": "/Users/me/notes.md"}), "");
    assert_eq!((edit.0.as_str(), edit.1.as_str()), ("파일을 고쳐도 될까요?", "파일: ~/notes.md\n작업 폴더 밖에 있어요."));
    let mail =
        say(&g, Kind::Outbox, "mcp__gmail__send_message", json!({"to": ["guest@example.com"], "subject": "예약 안내", "body": "See you\nat three."}), "");
    assert_eq!(
        mail,
        (
            "메일을 보내도 될까요?".into(),
            "받는 사람: guest@example.com\n제목: 예약 안내\n내용: \"See you at three.\"\n보낸 것은 되돌릴 수 없어요.".into(),
            true
        )
    );
    let ask = say(&g, Kind::Tools, "mcp__gemini-pro__gemini_ask", json!({"prompt": "Hello"}), "");
    assert_eq!((ask.0.as_str(), ask.1.as_str()), ("Gemini에게 물어봐도 될까요?", "받는 곳: Google Gemini\n보내는 내용: \"Hello\""));
    let room = json!({"channel": "#shop-news", "text": "Closed tomorrow"});
    let told = say(&g, Kind::Outbox, "mcp__slack__send_message", room, "");
    assert_eq!(
        told,
        ("메시지를 보내도 될까요?".into(), "받는 곳: 슬랙 · #shop-news\n보내는 내용: \"Closed tomorrow\"\n보낸 것은 되돌릴 수 없어요.".into(), true)
    );
    let coded = say(&g, Kind::Outbox, "mcp__slack__send_message", json!({"channel": "C08ABCDEF", "text": "네"}), "").1;
    assert!(!coded.contains("C08"), "{coded}");
    english([mail.1.as_str(), ask.1.as_str(), told.1.as_str()]);
}

const SOURCES: [&str; 9] = [
    include_str!("actions.rs"),
    include_str!("operations.rs"),
    include_str!("mod.rs"),
    include_str!("cmd.rs"),
    include_str!("progs.rs"),
    include_str!("git.rs"),
    include_str!("sends.rs"),
    include_str!("targets.rs"),
    include_str!("../labels.rs"),
];

#[test]
fn every_button_named_after_the_work_has_english() {
    let asked = SOURCES.iter().flat_map(|s| s.lines()).flat_map(crate::testing::korean_in).filter(|s| s.ends_with("도 될까요?"));
    let said: Vec<(String, String)> = asked.filter_map(|s| will(&s)).collect();
    assert!(said.len() > 60, "{said:?}");
    english(said.iter().flat_map(|(text, act)| [text.as_str(), act.as_str()]));
}

#[test]
fn every_question_can_be_the_title_of_the_last_card() {
    let asked = SOURCES.iter().flat_map(|s| s.lines()).flat_map(crate::testing::korean_in).filter(|s| s.ends_with("도 될까요?"));
    let said: Vec<String> = asked.map(|s| shall(&stem(&s).unwrap_or_else(|| panic!("{s}")))).collect();
    assert!(said.len() > 60, "{said:?}");
    english(said.iter().map(String::as_str));
}

#[test]
fn a_question_becomes_a_name() {
    for (question, want) in [
        ("파일을 지워도 될까요?", "파일 지우기"),
        ("GitHub에 변경 요청을 보내도 될까요?", "GitHub에 변경 요청 보내기"),
        ("웹 페이지를 읽어도 될까요?", "웹 페이지 읽기"),
        ("프로그램을 꺼도 될까요?", "프로그램 끄기"),
        ("메일을 보내도 될까요?", "메일 보내기"),
        ("시안을 골라 주세요", "시안을 골라 주세요"),
    ] {
        assert_eq!(noun(question), want);
    }
}

#[test]
fn addresses_are_read_the_way_people_write_them() {
    let gh = |u| git::slug(u).map(|(site, repo)| format!("{site} {repo}")).unwrap_or_default();
    assert_eq!(gh("git@github.com:me/shop.git"), "GitHub me/shop");
    assert_eq!(gh("https://gitlab.com/me/shop"), "GitLab me/shop");
    assert_eq!(gh("/home/me/shop.git"), "");
}

#[test]
fn diary_scripts_name_the_records_without_promising_that_the_whole_command_is_safe() {
    let read = r#"python3 -c "import sqlite3; c=sqlite3.connect('file:/sample/plop.db?mode=ro', uri=True)""#;
    let (title, detail, _) = cmd(Kind::Secret, read);
    assert_eq!(title, "plop 기록을 봐도 될까요?");
    assert!(detail.contains("다른 동작") && !detail.contains("바뀌는 것은 없어요"));
    assert_eq!(cmd(Kind::Secret, "cp /sample/plop.db /tmp/copy").0, "plop 기록 파일을 복사해도 될까요?");
    assert_eq!(cmd(Kind::Secret, "sqlite3 /sample/plop.db 'update a set b=1'").0, "plop 기록 파일에 접근해도 될까요?");
    assert!(cmd(Kind::Secret, &format!("{read}; cat .env")).0.contains("비밀번호"));
}
