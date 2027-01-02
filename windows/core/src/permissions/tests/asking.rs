//! 정하기, 카드, 답 기다리기. 저장소만 진짜이고 AI 는 부르지 않는다.
use super::super::judge::{self, decide_on};
use super::super::{caged, memory, overview, Call, Verdict};
use super::windows;
use crate::app::{App, A};
use crate::store::{memory_store, NewJob};
use serde_json::{json, Value};
use std::sync::Arc;

struct Bench {
    app: A,
    job: i64,
    conf: Arc<Value>,
    _rt: tokio::runtime::Runtime,
}

fn bench(conf: Value) -> Bench {
    let rt = tokio::runtime::Builder::new_multi_thread().worker_threads(1).enable_all().build().unwrap();
    let app = App::with(rt.handle().clone(), memory_store());
    let job = app.store.add_job(NewJob { raw: "올리기".into(), title: "올리기".into(), status: "running".into(), ..NewJob::default() });
    Bench { app, job, conf: Arc::new(conf), _rt: rt }
}

impl Bench {
    fn by(&self, job: i64, tool: &str, input: Value) -> Verdict {
        decide_on(&self.app, &Call { job: Some(job), tool, input: &input, id: "" }, None, self.conf.clone(), windows()).verdict
    }
    fn run(&self, cmd: &str) -> Verdict {
        self.by(self.job, "PowerShell", json!({"command": cmd}))
    }
    fn card(&self, cmd: &str) -> i64 {
        match self.run(cmd) {
            Verdict::Ask(id) => id,
            v => panic!("{cmd}: 카드가 아니라 {v:?}"),
        }
    }
    fn waiting(&self) -> i64 {
        self.app.store.n("SELECT COUNT(*) FROM asks WHERE status='pending'", [])
    }
    fn note(&self, id: i64) -> String {
        self.app.store.ask(id).unwrap().s("note").to_string()
    }
    fn remember(&self, id: i64) {
        let a = self.app.store.ask(id).unwrap();
        memory::add(&self.app.store, &memory::split(a.s("sig")), a.s("title"), a.s("what"), a.s("cat"), Some(id));
    }
}

fn denied(v: &Verdict) -> &str {
    match v {
        Verdict::Deny(m) => m,
        v => panic!("막지 않았어요: {v:?}"),
    }
}

#[test]
fn reading_passes_and_leaves_a_line() {
    let b = bench(json!({}));
    assert_eq!(b.run("Get-ChildItem"), Verdict::Allow);
    let a = b.app.store.one("SELECT * FROM asks", []).unwrap();
    assert_eq!((a.s("status"), a.s("note"), a.s("tool_name")), ("allowed", "자동 허용", "PowerShell"));
}

#[test]
fn permission_settings_describe_the_action_without_command_names() {
    let view = overview::overview(&json!({}));
    let items = view["items"].as_array().unwrap();
    let send = items.iter().find(|i| i["id"] == "send").unwrap();
    assert_eq!(send["label"], "외부 전송");
    assert!(send["desc"].as_str().unwrap().contains("메일과 메시지는 매번 확인"));
    for item in items {
        for word in ["git push", "(defaults)", "(data)", "바깥으로 보내기"] {
            assert!(!item.to_string().contains(word), "{item}");
        }
    }
}

/// 진행 화면은 이 기록에서 지금 하는 일을 읽는다.
#[test]
fn a_running_job_says_what_it_does_and_not_where() {
    let b = bench(json!({}));
    let at = |name: &str| json!({"file_path": format!("D:\\Work\\작업실\\projects\\out\\pages\\{name}"), "content": "x"});
    let mut seen = vec![];
    for (tool, input, now) in [
        ("Write", at("02.html"), "웹 페이지 만드는 중"),
        ("Edit", at("02.html"), "웹 페이지 고치는 중"),
        ("Edit", at("pages.py"), "코드 고치는 중"),
        ("Write", at("플롭-7-장보기.md"), "‘장보기’ 쓰는 중"),
        ("Write", at("data.json"), "파일 만드는 중"),
        ("Read", at("표지.png"), "사진 보는 중"),
        ("Grep", json!({"pattern": "x"}), "파일을 찾는 중"),
        ("mcp__blog__list_posts", json!({}), "글 목록 보는 중"),
        ("mcp__wiki__search_pages", json!({}), "페이지 찾는 중"),
        ("mcp__files__list_directory", json!({}), "폴더 내용 보는 중"),
        ("WebSearch", json!({"query": "한글 글꼴"}), "‘한글 글꼴’ 찾아보는 중"),
        ("PowerShell", json!({"command": "Get-ChildItem"}), "폴더 확인하는 중"),
        ("Bash", json!({"command": "cd /d/Work && grep -rn 제목 pages"}), "파일 찾아보는 중"),
        ("Bash", json!({"command": "sed -n '1,20p' pages/a.md"}), "파일 읽는 중"),
        ("Bash", json!({"command": "git -C /d/Work/pages status"}), "코드 기록 확인하는 중"),
        ("Bash", json!({"command": "echo 끝"}), "컴퓨터에서 확인하는 중"),
        ("PowerShell", json!({"command": "Get-ChildItem", "description": "글꼴이 있는지 보려고"}), "글꼴이 있는지 보는 중"),
    ] {
        assert_eq!(b.by(b.job, tool, input), Verdict::Allow, "{tool} {now}");
        let j = b.app.store.job(b.job).unwrap();
        assert_eq!(crate::threads::job_now(&j).as_deref(), Some(now));
        let name = crate::threads::text::process(&j, 1).remove(0);
        assert!(name.ends_with('기'), "{name}");
        seen.extend([now.to_string(), name]);
    }
    seen.retain(|t| !t.contains("글꼴이") && !t.contains('‘'));
    assert_eq!(crate::testing::without_english(&seen), [""; 0]);
}

#[test]
fn deleting_is_refused_with_another_way() {
    let b = bench(json!({}));
    let v = b.run("Remove-Item build -Recurse");
    assert!(denied(&v).contains("_정리대기"), "{v:?}");
}

#[test]
fn a_remembered_command_is_not_asked_again() {
    let b = bench(json!({}));
    let id = b.card("npm run build");
    assert!(b.app.store.decide(id, true, None));
    b.remember(id);
    assert_eq!(b.run("npm run build"), Verdict::Allow);
    // 같은 이름표에 다른 것을 붙이면 새 것만큼 다시 묻는다
    b.card("npm run build; node other.js");
    b.card("npm install left-pad");
}

/// 로그인된 Chrome 을 누르는 것은 Super 에서도 문(chrome)을 지난다.
#[test]
fn a_press_that_buys_is_left_to_the_person() {
    let b = bench(json!({"perm_level": "super"}));
    let (gate, tool) = (b.app.of::<super::super::chrome::Gate>(), |n: &str| format!("mcp__claude-in-chrome__{n}"));
    let tabs = "Tab Context:\n- Executed on tabId: 7\n- Available tabs:\n  • tabId 7: \"가게\" (\"https://shop.example.test/cart\")";
    gate.called(b.job, "f1", &tool("find"), &json!({"tabId": 7, "query": "단추"}));
    gate.result(b.job, "f1", &format!("ref_1 button \"결제하기\"\nref_2 button \"장바구니에 담기\"\n\n{tabs}"), false);
    let press = |n: i64| b.by(b.job, &tool("computer"), json!({"action": "left_click", "tabId": 7, "ref": format!("ref_{n}")}));
    assert!(denied(&press(1)).contains("내가 할 일"));
    assert_eq!(b.waiting(), 0, "맡긴 일은 멈추지 않고 사용자 몫으로 남긴다");
    assert_eq!(b.app.store.get(&format!("lastask:{}", b.job))["self"].as_array().map(Vec::len), Some(1));
    assert_eq!(press(2), Verdict::Allow);
    // 바로 답하는 대화는 끝에 모아 여쭐 자리가 없어 그 자리에서 묻는다
    b.app.store.update_job(b.job, json!({"kind": "quick"}));
    gate.called(b.job, "f2", &tool("find"), &json!({"tabId": 7, "query": "단추"}));
    gate.result(b.job, "f2", &format!("ref_1 button \"결제하기\"\n\n{tabs}"), false);
    let Verdict::Ask(id) = press(1) else { panic!("대화에서는 그 자리에서 묻는다") };
    let a = b.app.store.ask(id).unwrap();
    assert_eq!((a.s("status"), a.s("kind")), ("pending", "중요한 작업"));
}

/// Auto 는 마지막에 모아 여쭙지 않으니 그 자리에서 묻는다. 허락해도 다음 누르기는 다시 찾은 이름으로 본다.
#[test]
fn a_press_that_buys_is_asked_at_once_in_auto() {
    let b = bench(json!({"perm_level": "auto", "perm_review": {"off": true}}));
    let (gate, tool) = (b.app.of::<super::super::chrome::Gate>(), |n: &str| format!("mcp__claude-in-chrome__{n}"));
    let see = |id: &str, url: &str| {
        gate.called(b.job, id, &tool("find"), &json!({"tabId": 7, "query": "단추"}));
        gate.result(b.job, id, &format!("ref_1 button \"결제하기\"\n\nTab Context:\n  • tabId 7: \"가게\" (\"{url}\")"), false);
    };
    see("f1", "https://shop.example.test/cart");
    let click = json!({"action": "left_click", "tabId": 7, "ref": "ref_1"});
    memory::grant(&b.app.store, b.job, &["cat:press".into(), "cat:apps".into()]);
    let batch = json!({"actions": [{"name": "computer", "input": click}]});
    assert!(denied(&b.by(b.job, &tool("browser_batch"), batch)).contains("따로 부르면"));
    let v = b.by(b.job, &tool("computer"), click.clone());
    let Verdict::Ask(id) = v else { panic!("{v:?}") };
    let a = b.app.store.ask(id).unwrap();
    assert!(a.s("why").contains("'결제하기' 누르기. 결제나 제출처럼") && a.s("kind") == super::super::IMPORTANT, "{a:?}");
    assert!(denied(&b.by(b.job, &tool("computer"), click.clone())).contains("다시 찾는다"));
    see("f2", "http://localhost/");
    for level in ["manual", "auto", "super"] {
        let c = Bench {
            conf: Arc::new(json!({"perm_level": level})),
            app: b.app.clone(),
            job: b.job,
            _rt: tokio::runtime::Builder::new_current_thread().build().unwrap(),
        };
        assert!(denied(&c.by(c.job, &tool("computer"), click.clone())).contains("plop 의 화면"), "{level}");
    }
}

/// 앱 화면도 Chrome 과 같다: Super 와 Auto 는 이름을 아는 것만 묻고, 그 아래는 모르는 것도 그때마다 묻는다.
#[test]
fn a_press_in_an_app_goes_through_the_same_door() {
    let refs = super::super::pressgate::tests::snap("Mail", "창", &["보내기", "다음"]);
    let own = super::super::pressgate::tests::snap("plop", "창", &["Super"]);
    let click = |r: &str| json!({"command": format!("agent-desktop click {r}")});
    let said = |v: Verdict, b: &Bench| match v {
        Verdict::Ask(id) => b.app.store.ask(id).unwrap().s("why").to_string(),
        Verdict::Deny(m) => m,
        Verdict::Allow => "allowed".into(),
    };
    for (level, send, blind) in [
        ("basic", "보내기' 누르기. 결제나", "무엇을 누르는지 plop 이 이름으로"),
        ("manual", "보내기' 누르기. 결제나", "무엇을 누르는지 plop 이 이름으로"),
        ("auto", "보내기' 누르기. 결제나", "[실행하지 않음] 무엇을"),
        ("super", "내가 할 일", "[실행하지 않음] 무엇을"),
    ] {
        let b = bench(json!({"perm_level": level, "perm_review": {"off": true}}));
        memory::grant(&b.app.store, b.job, &["cat:press".into(), "cat:apps".into(), "cat:command".into()]);
        for (input, want) in [(click(&refs[0]), send), (json!({"command": "cliclick c:1,2"}), blind), (click(&own[0]), "사용자가 정하는 곳")] {
            let got = said(b.by(b.job, "Bash", input.clone()), &b);
            assert!(got.contains(want), "{level} {input}: {got}");
        }
        let plain = said(b.by(b.job, "Bash", click(&refs[1])), &b);
        assert!(!plain.contains("누르기.") && !plain.contains("이름으로"), "{level}: 이름을 아는 보통 단추는 단계대로 {plain}");
        assert!(plain == "allowed" || ["basic", "manual"].contains(&level), "{level}: {plain}");
    }
    // plop 밖의 세션은 그 창에 맡긴다
    let b = bench(json!({"perm_level": "super"}));
    for (tool, input, passes) in [
        ("Bash", click(&refs[0]), true),
        ("Bash", json!({"command": "cliclick c:1,2"}), true),
        ("Bash", click(&refs[1]), false),
        ("mcp__cua_repl__js", json!({"code": "x"}), true),
        ("mcp__computer-use__left_click", json!({"coordinate": [1, 2]}), true),
    ] {
        let call = Call { job: None, tool, input: &input, id: "" };
        let v = judge::elsewhere(&b.app, &call, "Claude 세션".into(), "claude", "C:/work/shop", b.conf.clone(), windows());
        assert_eq!(v.is_none(), passes, "{tool} {input}");
    }
}

/// Codex 의 화면 도구는 스크립트로 와서 무엇을 누르는지 알 수 없다.
#[test]
fn codex_never_presses_a_screen_unasked() {
    for level in ["auto", "super"] {
        let b = bench(json!({"perm_level": level}));
        for tool in ["mcp__cua_repl__js", "mcp__node_repl__js", "mcp__cua-repl__js", "mcp__unified-computer-use__cua_repl__js"] {
            let v = b.by(b.job, tool, json!({"code": "await tab.click('결제하기')"}));
            assert!(denied(&v).contains("Claude 가 맡아야"), "{level} {tool}: {v:?}");
        }
    }
    let b = bench(json!({"perm_level": "manual"}));
    memory::add(&b.app.store, &["도구:mcp__node_repl__js".into()], "x", "x", "tools", None);
    let v = b.by(b.job, "mcp__node_repl__js", json!({"code": "x"}));
    assert!(matches!(v, Verdict::Ask(_)), "기억해 둔 허락으로 지나가지 않는다: {v:?}");
}

#[test]
fn a_grant_for_one_job_stays_in_that_job() {
    let b = bench(json!({}));
    let id = b.card("winget install ffmpeg");
    memory::grant(&b.app.store, b.job, &["cat:install".into()]);
    assert_eq!(b.run("winget install ffmpeg"), Verdict::Allow);
    let other = b.app.store.add_job(NewJob { raw: "다른 일".into(), title: "다른 일".into(), ..NewJob::default() });
    assert!(matches!(b.by(other, "PowerShell", json!({"command": "winget install ffmpeg"})), Verdict::Ask(_)));
    assert_eq!(b.app.store.ask(id).unwrap().s("cat"), "install");
}

#[test]
fn what_cannot_be_read_is_never_granted_for_the_job() {
    let b = bench(json!({}));
    memory::grant(&b.app.store, b.job, &["cat:command".into()]);
    b.card("& $env:X");
}

#[test]
fn a_blocked_kind_and_the_line_of_life_hold_at_every_level() {
    for level in ["basic", "manual", "auto", "super"] {
        let b = bench(json!({"perm_level": level, "perm_review": {"off": true}}));
        denied(&b.run("Stop-Process -Name claude"));
        assert!(!matches!(b.run("Set-Content $env:APPDATA\\plop\\config.json '{}'"), Verdict::Allow), "{level}: plop 의 설정");
        assert!(!matches!(b.run("Remove-Item build"), Verdict::Allow), "{level}: 지우기");
    }
    let b = bench(json!({"perm_level": "auto", "permissions": {"web": "block"}, "perm_review": {"off": true}}));
    denied(&b.run("iwr https://example.com"));
}

#[test]
fn reading_only_changes_nothing() {
    let b = bench(json!({"perm_level": "read"}));
    assert_eq!(b.run("Get-ChildItem"), Verdict::Allow);
    denied(&b.run("'x' > 작업실\\a.txt"));
    denied(&b.run("npm run build"));
    denied(&b.by(b.job, "Write", json!({"file_path": "D:\\Work\\작업실\\a.md", "content": "x"})));
}

#[test]
fn super_writes_down_what_matters_and_asks_only_in_a_talk() {
    let b = bench(json!({"perm_level": "super"}));
    assert_eq!(b.run("npm run build"), Verdict::Allow);
    assert_eq!(b.run("'x' > $HOME\\a.txt"), Verdict::Allow);
    for cmd in ["cd C:\\shop && git push origin main", "cd C:\\shop && Remove-Item build", "cd C:\\shop && npm run deploy"] {
        assert!(denied(&b.run(cmd)).contains("적어 두었고"), "{cmd}");
    }
    assert_eq!(b.waiting(), 0, "맡긴 일은 하는 동안 묻지 않는다");
    b.app.store.update_job(b.job, json!({"kind": "quick"}));
    for cmd in [
        "git push origin main",
        "Remove-Item build",
        "Get-Content .env",
        r"Get-Content 'C:\Work\인증 키 (2).key'",
        "npm run deploy",
        "Set-ExecutionPolicy Bypass",
    ] {
        let id = b.card(cmd);
        let a = b.app.store.ask(id).unwrap();
        assert_eq!((a.s("kind"), a.s("sig")), ("중요한 작업", ""), "{cmd}");
        b.app.store.decide(id, true, None);
        b.card(cmd); // 한 번 허용해도 다음에 다시 묻는다
    }
}

#[test]
fn guide_text_and_file_names_across_levels() {
    let long = format!("python3 - <<'PY'\n# {}\nsample = '''if item.key == other.key {{}}'''\nPY", "설명 ".repeat(3100));
    for level in ["auto", "super"] {
        let b = bench(json!({"perm_level": level}));
        b.app.store.update_job(b.job, json!({"kind": "quick"})); // 그 자리에서 묻는 대화
        let run = |cmd: &str| {
            let input = json!({"command": cmd});
            let call = Call { job: Some(b.job), tool: "Bash", input: &input, id: "" };
            decide_on(&b.app, &call, Some("/Users/me/Work/workbench"), b.conf.clone(), super::unix()).verdict
        };
        for body in ["'Avoid /Google/Chrome/User Data/Default'", "'''예시\n/Library/Mail/\n/Google/Chrome/User Data/'''"] {
            let cmd = format!("python3 - <<'PY'\nfrom pathlib import Path\nPath('안내.txt').write_text({body})\nPY");
            assert_eq!(run(&cmd), Verdict::Allow, "{level}");
        }
        for cmd in ["cat design-tokens.json", "cat password-guide.txt", long.as_str()] {
            let v = run(cmd);
            if level == "super" {
                assert_eq!(v, Verdict::Allow);
            } else {
                assert!(denied(&v).contains("비밀 파일"));
            }
        }
        for cmd in ["cat .env", "python3 - <<'PY'\nfrom pathlib import Path\nPath('/Google/Chrome/User Data/안내.txt').write_text('hi')\nPY"] {
            let v = run(cmd);
            if level == "super" {
                assert!(matches!(v, Verdict::Ask(_)), "{v:?}");
            } else {
                assert!(denied(&v).contains("비밀 파일"));
            }
        }
    }
}

#[test]
fn auto_leaves_secrets_alone() {
    let b = bench(json!({"perm_level": "auto", "perm_review": {"off": true}}));
    assert!(denied(&b.run("Get-Content .env")).contains("비밀 파일"));
    assert_eq!(b.run("winget install ffmpeg"), Verdict::Allow);
}

#[test]
fn one_who_only_tries_things_out_in_a_cage_never_calls_for_a_person() {
    for level in ["auto", "super"] {
        let b = bench(json!({"perm_level": level}));
        // 읽어 내지 못할 만큼 긴 명령은 Auto 에서도 사람에게 묻는다
        let long = format!("$T='C:\\t'; & $T\\go.exe; {}", "node --test; ".repeat(120));
        let cage = caged::enter(&b.app, b.job);
        for cmd in [long.as_str(), "npm run build", "npm install left-pad", "'x' > $HOME\\a.txt"] {
            assert_eq!(b.run(cmd), Verdict::Allow, "{level}: {cmd}");
        }
        for cmd in ["git push origin main", "Get-Content .env", "Set-ExecutionPolicy Bypass"] {
            denied(&b.run(cmd));
        }
        drop(cage);
        assert_eq!(b.app.store.n("SELECT COUNT(*) FROM asks WHERE status='pending'", []), 0, "{level}");
        if level == "auto" {
            b.card(&long);
        }
    }
    // 하나하나 확인하겠다고 한 단계에서는 여기서도 묻는다
    let b = bench(json!({"perm_level": "manual"}));
    let _cage = caged::enter(&b.app, b.job);
    b.card("npm run build");
}

#[test]
fn the_level_of_a_job_wins() {
    let mut b = bench(json!({}));
    b.conf = Arc::new(json!({"perm_level": "auto", "perm_jobs": {b.job.to_string(): "read"}, "perm_review": {"off": true}}));
    denied(&b.run("npm run build"));
}

#[test]
fn a_refusal_and_a_late_answer_reach_the_ai() {
    let b = bench(json!({}));
    let id = b.card("git push");
    b.app.store.decide(id, false, Some("내일 올려요"));
    assert!(judge::wait(&b.app, id).unwrap_err().ends_with("사용자의 말: 내일 올려요"));
    let id = b.card("git push");
    b.app.store.x("UPDATE asks SET expires=1 WHERE id=?", [id]);
    assert_eq!(judge::wait(&b.app, id).unwrap_err(), super::super::EXPIRED);
}

#[test]
fn work_nobody_started_waits_only_briefly() {
    let b = bench(json!({}));
    let wait = |c: Value| overview::wait_for(&b.app, &c, b.app.store.job(b.job).as_ref());
    assert_eq!(wait(json!({})), 60);
    b.app.store.x("INSERT INTO entries(text, src, created) VALUES('빌드 실패', 'signal', 1)", []);
    b.app.store.x("UPDATE jobs SET entry_id=(SELECT MAX(id) FROM entries) WHERE id=?", [b.job]);
    assert_eq!((wait(json!({})), wait(json!({"ask_wait_outside_min": 25})), wait(json!({"ask_wait_min": 5}))), (10, 25, 5));
    let id = b.card("git push");
    b.app.store.x("UPDATE asks SET expires=1 WHERE id=?", [id]);
    judge::wait(&b.app, id).unwrap_err();
    assert_eq!(wait(json!({})), 2, "한 번 답이 없었으면 다음 카드는 더 짧게 기다린다");
}

#[test]
fn a_card_goes_away_with_its_job() {
    let b = bench(json!({}));
    let id = b.card("git push");
    b.app.store.update_job(b.job, json!({"status": "canceled"}));
    judge::tick(&b.app);
    assert_eq!(b.app.store.ask(id).unwrap().s("status"), "expired");
    assert_eq!(b.note(id), "");
}

#[test]
fn the_card_speaks_plainly() {
    let b = bench(json!({}));
    let a = b.app.store.ask(b.card("git push origin main")).unwrap();
    let card = b.app.store.ask_card(&a);
    assert_eq!(card["title"], "GitHub에 올려도 될까요?");
    assert_eq!(card["does"], json!(["코드 저장소에 올리기"]));
    assert_eq!(card["if_yes"], "내용이 외부로 전송돼요. 전송한 뒤에는 되돌리기 어려워요.");
    assert_eq!(card["detail"], "git push origin main");
    assert_eq!(card["remember"], true);
}

#[test]
fn a_secret_file_in_the_work_folder_is_not_called_outside() {
    let b = bench(json!({}));
    let Verdict::Ask(id) = b.by(b.job, "Read", json!({"file_path": r"D:\Work\.env"})) else { panic!("묻지 않았어요") };
    let card = b.app.store.ask_card(&b.app.store.ask(id).unwrap());
    assert_eq!(card["title"], "비밀번호가 든 파일을 봐도 될까요?");
    assert_eq!(card["why"], "'비밀 파일 접근' 종류는 매번 묻게 되어 있어요. 설정의 권한에서 바꿀 수 있어요.");
}

#[test]
fn a_pass_is_used_once() {
    let b = bench(json!({}));
    memory::pass_give(&b.app.store, "Bash", "{}", 1, None);
    assert!(!memory::pass_take(&b.app.store, "Bash", "{\"a\":1}"));
    assert!(memory::pass_take(&b.app.store, "Bash", "{}"));
    assert!(!memory::pass_take(&b.app.store, "Bash", "{}"));
}

#[test]
fn a_session_outside_is_let_through_or_stopped_and_never_gets_a_card() {
    let b = bench(json!({"perm_level": "auto", "perm_engines": {"codex": "basic"}}));
    let ask = |engine: &str, tool: &str, input: Value| {
        let call = Call { job: None, tool, input: &input, id: "" };
        judge::elsewhere(&b.app, &call, "Claude 세션 · 가게".into(), engine, "C:/work/shop", b.conf.clone(), windows()).map(|d| d.verdict)
    };
    let run = |engine: &str, cmd: &str| ask(engine, "PowerShell", json!({"command": cmd}));
    assert_eq!(run("claude", "Get-ChildItem"), Some(Verdict::Allow));
    assert!(matches!(run("claude", "Get-Content .env"), Some(Verdict::Deny(_))), "비밀 파일");
    // 사람이 정할 것은 그 AI 의 창에 맡긴다
    assert_eq!(run("codex", "npm install left-pad"), None, "AI 마다 정해 둔 단계");
    assert_eq!(run("claude", "taskkill /IM claude.exe /F"), None);
    assert_eq!(ask("claude", "AskUserQuestion", json!({"questions": []})), None);
    let rows = b.app.store.q("SELECT status, frm, note FROM asks ORDER BY id", []);
    let said: Vec<&str> = rows.iter().map(|a| a.s("status")).collect();
    assert_eq!(said, ["allowed", "denied", "passed", "passed"]);
    assert_eq!((rows[0].s("frm"), rows[2].s("note")), ("Claude 세션 · 가게", &*format!("{}: Claude·plop·원격 연결 끄기", pc!("PC 에서 직접 묻기"))));
}

#[test]
fn a_session_outside_presses_a_page_only_when_its_own_window_says_so() {
    let b = bench(json!({"perm_level": "super", "perm_outside": "super"}));
    let ask = |input: Value| {
        let call = Call { job: None, tool: "mcp__claude-in-chrome__computer", input: &input, id: "" };
        judge::elsewhere(&b.app, &call, "x".into(), "claude", "/tmp", b.conf.clone(), super::unix()).map(|d| d.verdict)
    };
    assert_eq!(ask(json!({"action": "left_click", "tabId": 7, "coordinate": [1, 2]})), None);
    assert_eq!(ask(json!({"action": "key", "tabId": 7, "text": "Return"})), None);
    assert_eq!(ask(json!({"action": "screenshot", "tabId": 7})), Some(Verdict::Allow));
}

#[cfg(target_os = "macos")]
#[test]
fn super_reads_cloud_documents_with_parentheses_but_protects_settings() {
    let b = bench(json!({"perm_level": "super"}));
    let run = |file: &str| {
        let input = json!({"command": format!(r#"npx -y kordoc@4.24.52 "/Users/me/Library/{file}" --keep-layout-tables -o "/Users/me/Work/결과.md""#)});
        let call = Call { job: Some(b.job), tool: "Bash", input: &input, id: "" };
        decide_on(&b.app, &call, Some("/Users/me/Work"), b.conf.clone(), super::mac::mac()).verdict
    };
    for path in [
        "CloudStorage/GoogleDrive-demo/내 드라이브/미술/(000)계획서.hwp",
        "CloudStorage/OneDrive-demo/[팀] 자료/계획서 (2).hwpx",
        "Mobile Documents/com~apple~CloudDocs/초안(1).hwp",
    ] {
        assert_eq!(run(path), Verdict::Allow, "{path}");
    }
    assert_eq!(b.app.store.n("SELECT COUNT(*) FROM asks WHERE status='pending'", []), 0);
    for path in ["Launch*/a.plist", "Preferences/(설정).plist", "CloudStorage/test/../../LaunchAgents/(a).plist", "CloudStorage/test/(자료)/.env"] {
        assert!(matches!(run(path), Verdict::Ask(_) | Verdict::Deny(_)), "{path}");
    }
}

/// Windows 경로는 실제 파일을 열지 않고 검사한다. Mac에서도 같은 판정을 확인한다.
#[test]
fn windows_cloud_documents_with_parentheses_do_not_unprotect_settings() {
    let b = bench(json!({"perm_level": "super"}));
    let read = |path: &str| b.by(b.job, "Read", json!({"file_path":path}));
    for path in [r"C:\Users\user\OneDrive\팀 자료\계획서 (2).hwpx", r"D:\Work\공유 폴더\(000)계획서.hwp"] {
        assert_eq!(read(path), Verdict::Allow, "{path}");
    }
    assert_eq!(b.app.store.n("SELECT COUNT(*) FROM asks WHERE status='pending'", []), 0);
    for path in [r"C:\Users\user\OneDrive\(팀)\.env", r"C:\Users\user\.ssh\id_rsa"] {
        assert!(matches!(read(path), Verdict::Ask(_) | Verdict::Deny(_)), "{path}");
    }
}
