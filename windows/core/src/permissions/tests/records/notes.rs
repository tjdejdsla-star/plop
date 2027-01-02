//! 본문의 길이와 예문만 바꿔도 같은 저장 요청으로 판정해야 한다.
use super::{json, Verdict, Work};

#[test]
fn auto_tool_actions_reach_the_job_as_steps() {
    let b = Work::new();
    let get = |path: &str| b.plop.call("GET", path, json!(null)).unwrap();
    for (tool, step, now) in [
        ("mcp__blog__list_posts", "글 목록 보기", "글 목록 보는 중"),
        ("mcp__wiki__search_pages", "페이지 찾기", "페이지 찾는 중"),
        ("mcp__files__list_directory", "폴더 내용 보기", "폴더 내용 보는 중"),
    ] {
        assert_eq!(b.request(tool, &json!({}), "auto"), Verdict::Allow);
        let j = b.plop.store().job(b.job).unwrap();
        assert_eq!(j.json("notes").as_array().unwrap().last().unwrap()["t"], format!("자동 허용: {step}"));
        assert_eq!(crate::threads::text::process(&j, 1), [step]);
        let detail = get(&format!("/jobs/{}", b.job));
        assert_eq!(detail["job"]["now"], now);
        assert_eq!(detail["job"]["notes"].as_array().unwrap().last().unwrap()["t"], step);
        let log = get(&format!("/permissions/log?job={}", b.job));
        assert_eq!(log["rows"][0]["what"], step);
        let original = b.plop.store().ask(log["rows"][0]["id"].as_i64().unwrap()).unwrap();
        assert_eq!(original.s("tool_name"), tool);
        assert_eq!(get("/acts")["acts"][0]["does"], json!([step]));
    }
}

#[test]
fn mail_and_calendar_keep_the_same_action_in_progress_and_history() {
    let b = Work::new();
    let get = |path: &str| b.plop.call("GET", path, json!(null)).unwrap();
    for (tool, input, step, now) in [
        ("mcp__gmail__search_messages", json!({"query":"모임 공지"}), "메일 찾기", "메일 찾는 중"),
        ("mcp__google_calendar__list_events", json!({}), "일정 목록 보기", "일정 목록 보는 중"),
        ("mcp__gmail__create_draft", json!({"subject":"모임 안내"}), "메일 초안 저장하기", "메일 초안 저장하는 중"),
        ("mcp__google_calendar__create_event", json!({"summary":"모임"}), "일정 만들기", "일정 만드는 중"),
        ("mcp__gmail__send_message", json!({"to":"test@example.com","subject":"test","body":"test"}), "메일 보내기", "메일 보내는 중"),
    ] {
        // 전송은 먼저 물어야 한다. 시험용 저장소의 카드에만 답하고 실제 도구는 부르지 않는다.
        let sending = tool == "mcp__gmail__send_message";
        if sending {
            let Verdict::Ask(id) = b.request(tool, &input, "basic") else { panic!("보내기 전에는 물어야 한다") };
            assert_eq!(get("/acts")["acts"][0]["does"], json!([step]));
            let card = b.plop.store().ask(id).unwrap();
            assert!(card.s("title").contains("메일") && card.s("what").contains("test@example.com"));
            assert!(b.plop.store().decide(id, true, None));
        } else {
            assert_eq!(b.request(tool, &input, "super"), Verdict::Allow, "{tool}");
        }
        let job = get(&format!("/jobs/{}", b.job));
        assert_eq!(job["job"]["now"], now, "{tool}");
        assert_eq!(job["job"]["notes"].as_array().unwrap().last().unwrap()["t"], step, "{tool}");
        assert_eq!(crate::threads::text::process(&b.plop.store().job(b.job).unwrap(), 1), [step]);
        let expected = if sending { "메일 보내기: test → test@example.com" } else { step };
        assert_eq!(get(&format!("/permissions/log?job={}", b.job))["rows"][0]["what"], expected, "{tool}");
        assert_eq!(get("/acts")["acts"][0]["does"], json!([step]), "{tool}");
    }
}

#[test]
fn a_refused_email_does_not_look_like_a_send_in_progress() {
    let b = Work::new();
    let input = json!({"to":"test@example.com", "subject":"test", "body":"test"});
    let Verdict::Ask(id) = b.request("mcp__gmail__send_message", &input, "basic") else { panic!("보내기 전에는 물어야 한다") };
    assert!(b.plop.store().decide(id, false, None));
    let job = b.plop.store().job(b.job).unwrap();
    assert!(job.json("notes").as_array().unwrap().last().unwrap()["t"].as_str().unwrap().contains("거절"));
    assert_ne!(crate::threads::text::doing(&job).as_deref(), Some("메일 보내는 중"));
}

fn saves(path: &str, text: &str) -> Vec<String> {
    let py = |code: String| format!("python3 - <<'PY'\nfrom pathlib import Path\n{code}\nPY");
    vec![
        format!("cat > '{path}' <<'END'\n{text}\nEND"),
        format!("cat <<\"END\" >> \"{path}\"\n{text}\nEND"),
        format!("cat > '{path}' <<END\n{text}\nEND"),
        format!("printf '%s\\n' '{text}' > '{path}'"),
        format!("echo '{text}' >> '{path}'"),
        format!("python3 -c 'from pathlib import Path; Path(\"{path}\").write_text(\"\"\"{text}\n\"\"\")'"),
        py(format!("Path('{path}').write_text('''{text}''', encoding='UTF-8')")),
        py(format!("out = Path('{path}')\nout.write_text('''{text}''', encoding='utf-8')")),
        py(format!("out = Path('{path}')\nmsg = r'''{text}'''\nout.write_text(msg)\nprint(out)")),
        py(format!("note = '''{text}'''; Path('{path}').write_text(note)")),
        py(format!("open('{path}', 'w', encoding='utf8').write('''{text}''')")),
        py(format!("with open('{path}', 'a', encoding='utf-8') as f:\n    f.write('''{text}''')")),
    ]
}

#[test]
fn a_literal_example_is_not_a_file_or_an_action() {
    let b = Work::new();
    let mut asked = vec![];
    for n in [1, 3100] {
        for (i, example) in [
            "let a = item.key\nopen(\"my server.key\")\n/Google/Chrome/User Data/Default",
            "rm sample.txt\nsudo echo 안내",
            "git push origin main",
            "import smtplib\n/Library/Keychains/",
        ]
        .iter()
        .enumerate()
        {
            let text = format!("{}\n{example}", "안내 ".repeat(n));
            for (k, cmd) in saves("안내 (1).md", &text).iter().enumerate() {
                if b.run(cmd, "super") != Verdict::Allow {
                    asked.push((n, i, k));
                }
            }
        }
    }
    assert!(asked.is_empty(), "{asked:?}");
    b.no_cards();
}

#[test]
fn the_output_file_is_checked_even_when_the_example_is_harmless() {
    let b = Work::talk();
    let mut missed = vec![];
    for n in [1, 3100] {
        for path in ["my server (1).key", ".ssh/안내.md", "/Google/Chrome/User Data/안내.md", "password (backup).txt"] {
            for (k, cmd) in saves(path, &"안내 ".repeat(n)).iter().enumerate() {
                if !b.secret("Bash", &json!({"command": cmd})) {
                    missed.push((n, path, k));
                }
            }
        }
    }
    assert!(missed.is_empty(), "{missed:?}");
}

#[test]
fn a_credential_destination_keeps_its_own_reason_for_asking() {
    let b = Work::talk();
    let mut missed = vec![];
    for n in [1, 3100] {
        let text = format!("{}\nrm sample.txt\n/Library/Keychains/", "안내 ".repeat(n));
        for (k, cmd) in saves("인증 키 (1).pem", &text).iter().enumerate() {
            if !b.secret("Bash", &json!({"command": cmd})) {
                missed.push((n, k));
            }
        }
    }
    assert!(missed.is_empty(), "{missed:?}");
}

#[test]
fn examples_never_hide_a_second_action_or_an_expansion() {
    let b = Work::talk();
    for n in [1, 3100] {
        let text = "안내 ".repeat(n);
        let py = format!("python3 - <<'PY'\nfrom pathlib import Path\nout = Path('안내.md')\nmsg = '''{text}'''");
        for (k, cmd) in [
            format!("{py}\nout.write_text(msg)\nprint(open('my server.key').read())\nPY"),
            format!("{py}\nout = Path('my server.key')\nout.write_text(msg)\nPY"),
            format!("{py}\nout.write_text(msg + open('my server.key').read())\nPY"),
            format!("python3 - <<'PY'\nwith open('my server.key', 'r') as f:\n    print(f.read())\n# {text}\nPY"),
            format!("cat > 안내.md <<END\n{text}\n$(cat 'my server.key')\nEND"),
            format!("printf '%s' \"{text}$(cat 'my server.key')\" > 안내.md"),
            format!("echo '{text}' > 안내.md && cat 'my server.key'"),
            format!("python3 -c \"open('my server.key', 'w').write('''{text}''')\""),
        ]
        .iter()
        .enumerate()
        {
            assert!(b.secret("Bash", &json!({"command": cmd})), "{n} {k}");
        }
        for action in ["git push origin main", "python3 -c 'import smtplib'", "rm original.txt"] {
            let cmd = format!("cat > 안내.md <<'END'\n{text}\nEND\n{action}");
            assert!(matches!(b.run(&cmd, "super"), Verdict::Ask(_)), "{n} {action}");
        }
    }
}

#[test]
fn only_literal_documents_get_the_exception() {
    let b = Work::talk();
    let text = format!("{}\nopen(\"my server.key\")", "안내 ".repeat(3100));
    for ext in ["MD", "markdown", "txt", "html", "HTM", "rst"] {
        let cmd = format!("cat <<'END-DOC' > '문서 [1]/안내 (2).{ext}'\n{text}\nEND-DOC");
        assert_eq!(b.run(&cmd, "super"), Verdict::Allow, "{ext}");
    }
    b.no_cards();
    for cmd in [
        format!("cat <<'END' > run.sh\n{text}\nEND"),
        format!("cat <<'END' > \"$DIR/안내.md\"\n{text}\nEND"),
        format!("python3 - <<'PY'\nfrom pathlib import Path\nPath(filename).write_text('''{text}''')\nPY"),
        format!("python3 - <<'PY'\nfrom pathlib import Path\nPath('안내.md').write_text(f'''{text}''')\nPY"),
    ] {
        assert!(b.secret("Bash", &json!({"command": cmd})));
    }
}

#[test]
fn writing_a_note_uses_the_same_protected_destinations_as_the_file_tool() {
    let b = Work::talk();
    let text = "안내 ".repeat(3100);
    for path in ["/Google/Chrome/User Data/안내.md", ".ssh/안내.md", "자료/서버 (1).pem"] {
        assert!(b.secret("Write", &json!({"file_path": path, "content": text})), "{path}");
    }
    for path in ["/etc/안내.md", "/Users/me/Work/web-apps/안내.md", "/Users/me/Library/Application Support/plop/안내.md"] {
        let input = json!({"file_path": path, "content": text});
        assert!(matches!(b.request("Write", &input, "super"), Verdict::Ask(_)), "{path}");
        for (k, cmd) in saves(path, &text).iter().enumerate() {
            assert!(matches!(b.run(cmd, "super"), Verdict::Ask(_)), "{path} {k}");
        }
    }
}
