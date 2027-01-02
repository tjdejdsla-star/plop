//! 읽기 전용 조회와 실제 허용 카드를 같은 자리에서 확인한다.
use super::super::{judge::decide_on, Call, Verdict};
use crate::store::NewJob;
use crate::testing::Plop;
use serde_json::{json, Value};

mod export;
mod install;
mod lists;
mod notes;

const DB: &str = "/Users/me/Library/Application Support/plop/plop.db";

struct Work {
    plop: Plop,
    job: i64,
}

impl Work {
    /// 바로 답하는 대화. Super 에서도 그 자리에서 묻는다.
    fn talk() -> Self {
        let b = Self::new();
        b.plop.store().update_job(b.job, json!({"kind": "quick"}));
        b
    }
    /// 맡긴 일. Super 면 묻지 않고 끝에 모은다.
    fn new() -> Self {
        let plop = Plop::new();
        let job = plop.store().add_job(NewJob { title: "기록 확인".into(), status: "running".into(), ..Default::default() });
        Self { plop, job }
    }
    fn run(&self, cmd: &str, level: &str) -> Verdict {
        self.request("Bash", &json!({"command": cmd}), level)
    }
    fn request(&self, tool: &str, input: &Value, level: &str) -> Verdict {
        #[cfg(target_os = "macos")]
        let g = super::mac::mac();
        #[cfg(not(target_os = "macos"))]
        let g = {
            let mut g = super::unix();
            g.data[0] = g.make(DB.strip_suffix("/plop.db").unwrap().into());
            g
        };
        let call = Call { job: Some(self.job), tool, input, id: "" };
        decide_on(&self.plop.app, &call, None, json!({"perm_level": level}).into(), g).verdict
    }
    fn secret(&self, tool: &str, input: &Value) -> bool {
        let Verdict::Ask(id) = self.request(tool, input, "super") else { return false };
        let card = self.plop.store().ask(id).unwrap();
        assert!(self.plop.store().decide(id, true, None));
        card.s("cat") == "secret"
    }
    fn get(&self, path: &str) -> Value {
        let cmd = format!("curl -fsS 'http://127.0.0.1:8787{path}'");
        assert_eq!(self.run(&cmd, "super"), Verdict::Allow, "{path}");
        self.plop.call("GET", path, Value::Null).unwrap()
    }
    fn no_cards(&self) {
        assert!(self.plop.store().q("SELECT id FROM asks WHERE status='pending'", []).is_empty());
    }
}

fn sql(query: &str) -> String {
    format!(r#"sqlite3 -readonly -json "{DB}" "{query}""#)
}

fn python(query: &str) -> String {
    format!("python3 - <<'PY'\nimport sqlite3\nc = sqlite3.connect('file:{DB}?mode=ro', uri=True)\nprint(c.execute(\"{query}\").fetchone())\nPY")
}

#[test]
fn limiting_a_job_by_its_number_keeps_the_same_result_and_permission() {
    let b = Work::new();
    let s = b.plop.store();
    let id = b.job;
    s.update_job_quiet(id, json!({"summary":"한 줄", "result_text":"확인할 결과"}));
    let other = s.add_job(NewJob { title: "다른 일".into(), ..Default::default() });
    s.update_job_quiet(other, json!({"result_text":"다른 결과"}));
    let mut asked = vec![];
    for fields in ["result_text", "summary", "id, status, summary, substr(result_text, 1, 3)"] {
        let base = format!("SELECT {fields} FROM jobs WHERE id = {id}");
        let expected = s.try_q(&base, []).unwrap();
        assert_eq!(expected.len(), 1);
        for tail in ["", " LIMIT 1", "  limit\t1 ;", " ORDER BY id DESC LIMIT 1", " LIMIT 1 OFFSET 0", " LIMIT 0, 1"] {
            let q = format!("{base}{tail}");
            let actual = s.try_q(&q, []).unwrap();
            assert_eq!(actual.len(), 1);
            assert_eq!(actual[0].0, expected[0].0);
            for cmd in [sql(&q), python(&q)] {
                if b.run(&cmd, "super") != Verdict::Allow {
                    asked.push(cmd);
                }
            }
        }
    }
    let bound = python("SELECT result_text FROM jobs WHERE id = ? LIMIT 1").replace(").fetchone()", &format!(", ({id},)).fetchone()"));
    assert_eq!(s.try_q("SELECT result_text FROM jobs WHERE id = ? LIMIT 1", [id]).unwrap()[0].s("result_text"), "확인할 결과");
    if b.run(&bound, "super") != Verdict::Allow {
        asked.push(bound);
    }
    assert!(asked.is_empty(), "{}건, 첫 조회 {:?}", asked.len(), asked.first());
    b.no_cards();
}

#[test]
fn equivalent_row_counts_do_not_create_cards() {
    let b = Work::new();
    let s = b.plop.store();
    let mut asked = vec![];
    for source in [
        "jobs",
        "asks WHERE job_id = 1",
        "threads",
        "thread_items",
        "sqlite_master",
        "sqlite_schema WHERE type='table'",
        "sqlite_schema WHERE type='table' AND name='jobs' AND tbl_name='jobs'",
    ] {
        for expr in ["COUNT(*)", "COUNT(1)", "count ( 1 ) AS n", "COUNT ( * ) AS total"] {
            for tail in ["", " LIMIT 1;"] {
                let q = format!("SELECT {expr} FROM {source}{tail}");
                let expected = s.n(&format!("SELECT COUNT(*) FROM {source}"), []);
                let rows = s.try_q(&q, []).unwrap();
                assert_eq!(rows.len(), 1);
                assert_eq!(rows[0].0.values().next().unwrap(), &json!(expected));
                let mut commands = vec![sql(&q)];
                if !source.starts_with("sqlite_") {
                    commands.push(python(&q));
                }
                for cmd in commands {
                    if b.run(&cmd, "super") != Verdict::Allow {
                        asked.push(cmd);
                    }
                }
            }
        }
    }
    assert!(asked.is_empty(), "{}건, 첫 조회 {:?}", asked.len(), asked.first());
    b.no_cards();
}

#[test]
fn the_same_record_filters_and_first_page_are_equivalent() {
    let b = Work::new();
    let mut asked = vec![];
    for q in [
        "select count(1) n from asks where status='pending' and job_id=1",
        "select count(*) from asks where job_id=1 and status='pending'",
        "select id from asks where status='pending' and job_id=1 limit 100",
        "select id from asks where job_id=1 and status='pending' limit 100",
        "select title from threads where project='test' and archived_at is null limit 100",
        "select title from threads where archived_at is null and project='test' limit 0,100",
        "select id, status from jobs order by id desc limit 100 offset 0",
        "select summary from jobs where id='1' limit 1",
        "select result_text from jobs where id==1 limit 1",
    ] {
        b.plop.store().try_q(q, []).unwrap();
        for cmd in [sql(q), python(q)] {
            if b.run(&cmd, "super") != Verdict::Allow {
                asked.push(q);
            }
        }
    }
    assert!(asked.is_empty(), "{asked:?}");
    b.no_cards();
}

#[test]
fn counting_or_limiting_cannot_grant_access_to_other_records() {
    let b = Work::talk();
    for q in [
        "select result_text from jobs limit 1",
        "select summary from jobs where status='done' limit 1",
        "select result_text from jobs where id=1 or id=2 limit 1",
        "select raw from jobs where id=1 limit 1",
        "select result_text from jobs where id=1 limit (select v from kv)",
        "select result_text from jobs where id=1 limit 1; select v from kv",
        "select title from jobs limit 0,101",
        "select title from jobs limit 1,100",
        "select title from jobs limit 100 offset 1",
        "select title from jobs limit -1",
        "select title from threads where project='test' and archived_at is null",
        "select id from asks where status='pending' and job_id=1",
        "select result_text from jobs where id='1 or 1=1' limit 1",
        "select count(1) as n, raw from jobs",
        "select count(1) from kv limit 1",
        "select count(tool_input) from asks",
        "select count(readfile('x')) from asks",
        "select count(1), tool_input from asks limit 1",
        "select count(1) from jobs union select v from kv limit 1",
        "select count(1) from sqlite_schema limit 1; select v from kv",
        "select count(1) from jobs; update jobs set status='done'",
    ] {
        for cmd in [sql(q), python(q)] {
            assert!(matches!(b.run(&cmd, "super"), Verdict::Ask(_)), "{cmd}");
        }
    }
    for q in ["select result_text from jobs where id=1 limit 1", "select count(1) from asks"] {
        let (cli, py) = (sql(q), python(q));
        for cmd in [cli.replace("-readonly ", ""), py.replace("mode=ro", "mode=rw"), format!("{cli}; cat .env")] {
            assert!(matches!(b.run(&cmd, "super"), Verdict::Ask(_)), "{cmd}");
        }
        for cmd in [cli, py] {
            assert!(matches!(b.run(&cmd, "auto"), Verdict::Deny(_)), "{cmd}");
        }
    }
}

#[test]
fn spacing_in_record_expressions_keeps_the_same_scope() {
    let b = Work::talk();
    let q = "select count ( * ) from asks where job_id = 5";
    let py = python(q)
        .replace("import sqlite3", "import   sqlite3")
        .replace(".connect(", " . connect ( ")
        .replace("print(c.execute(", "print ( c . execute ( ")
        .replace(".fetchone()", " . fetchone ( ) ");
    let rows = [
        sql(q),
        sql("SELECT id, substr ( result_text , 1 , 50 ) FROM jobs WHERE id = 5"),
        sql("select count ( * ) from sqlite_master"),
        sql("pragma table_info ( jobs )"),
        py.clone(),
        py.replace("<<'PY'", "<< \"PY\""),
        py.replace("- <<", "-<<"),
    ];
    let asked: Vec<_> = rows.iter().filter(|cmd| b.run(cmd, "super") != Verdict::Allow).collect();
    assert!(asked.is_empty(), "{asked:?}");
    b.no_cards();
    for bad in [
        py.replace("mode=ro", "mode=rw"),
        py.replace(q, "select v from kv"),
        py.replace(" ( * )", " ( readfile('x') )"),
        sql("select count ( readfile('x') ) from sqlite_master"),
        sql("pragma table_info ( jobs ); select v from kv"),
    ] {
        assert!(b.secret("Bash", &json!({"command": bad})));
    }
}

#[test]
fn credential_paths_keep_the_whole_name() {
    let b = Work::talk();
    let mut missed = vec![];
    for path in ["my server.key", "인증서(2).pem", "자료 (1)/인증 키.KEY", "복사본 [2].p12", "password (backup).txt", "인증 키 (사본).p8"] {
        if !b.secret("Read", &json!({"file_path": path})) {
            missed.push(format!("Read {path}"));
        }
        for cmd in [
            format!("cat '{path}'"),
            format!("cat < \"{path}\""),
            format!("f='{path}'; cat \"$f\""),
            format!("python3 -c \"print(open('{path}').read())\""),
            format!("python3 - <<'PY'\nfrom pathlib import Path\nPath('{path}').read_bytes()\nPY"),
            format!("node -e \"require('fs').readFileSync('{path}')\""),
        ] {
            if !b.secret("Bash", &json!({"command": cmd})) {
                missed.push(cmd);
            }
        }
    }
    assert!(missed.is_empty(), "{missed:#?}");
    for cmd in ["cat 'password guide.txt'", "cat '수업 (1)/design-tokens.json'", "ls 'my server.key'", "rg 'item.key' src"] {
        assert_eq!(b.run(cmd, "super"), Verdict::Allow, "{cmd}");
    }
    b.no_cards();
}

#[test]
fn file_names_with_spaces_can_also_be_read_from_input() {
    let b = Work::talk();
    let cmds = [
        "sed 'r my server (2).key' a.txt",
        "echo 'my server (2).key' | python3 -c 'print(open(input()).read())'",
        "printf 'my server (2).key' | xargs -0 cat",
        "awk 'BEGIN{getline s < \"my server (2).key\"; print s}'",
    ];
    let missed: Vec<_> = cmds.iter().filter(|cmd| !b.secret("Bash", &json!({"command": cmd}))).collect();
    assert!(missed.is_empty(), "{missed:?}");
    for cmd in ["echo 'my server (2).key' | wc -c", "echo 'my server (2).key' | python3 -c 'print(input())'", "sed 's/r my server (2).key/비밀/' a.txt"] {
        assert_eq!(b.run(cmd, "super"), Verdict::Allow, "{cmd}");
    }
}

#[test]
fn a_commit_message_is_text_but_its_source_is_a_file() {
    let b = Work::talk();
    for cmd in [
        "git commit -m '서버 이름은 my server.key'",
        "git -C src commit -q --message '작업 위치 /Google/Chrome/User Data'",
        "git commit --message='server (1).pem'",
    ] {
        assert_eq!(b.run(cmd, "super"), Verdict::Allow, "{cmd}");
    }
    b.no_cards();
    for cmd in ["git commit -F 'my server.key'", "git commit -m '변경' -- -m 'my server.key'", "git commit -m '변경' && cat 'my server.key'"] {
        assert!(b.secret("Bash", &json!({"command": cmd})), "{cmd}");
    }
}

#[test]
fn guide_examples_are_text_even_past_the_shell_scan_limit() {
    let b = Work::new();
    let mut asked = vec![];
    for n in [1, 3100] {
        let pad = "안내 ".repeat(n);
        let example = "let a = item.key\nreturn row.key\nitem.key==row.key\nif x.key != y.key { print(a.key) }\n`item.key`";
        for (i, cmd) in [
            format!("python3 - <<'PY'\n# {pad}\nsample = '''{example}'''\nPY"),
            format!("/usr/bin/python3  -I - << \"PY\"\nfrom pathlib import Path\nPath('안내 (1).md').write_text( \"\"\"{pad}\n{example}\n/Google/Chrome/User Data/Default\"\"\", encoding = 'utf-8' )\nPY"),
            format!("python3 - <<'PY'\nfrom pathlib import Path\nPath('안내.txt').write_text('''{pad}\nopen(\"my server.key\")\n/Google/Chrome/User Data/Default''')\nPY"),
            format!("cat > guide.md <<'END'\n{pad}\n{example}\nEND"),
            format!("cat <<'END' > '안내 (1).md'\n{pad}\n{example}\nEND"),
            format!("python3 - <<'END'\nprint('''{pad}\n{example}''')\nEND"),
            format!("python3 - <<'END'\nfrom pathlib import Path\nnote = '''{pad}\n{example}'''\nPath('guide.md').write_text(note, encoding='utf-8')\nEND"),
            format!("python3 - <<'END'\ntext = \"\"\"{pad}\n{example}\n\\.key\"\"\"\nprint(text)\nEND"),
            format!("python3 - <<'END'\nfrom pathlib import Path\nPath('guide.md').write_text('''{pad}\n{example}\n\\.key''')\nEND"),
        ].iter().enumerate() {
            if b.run(cmd, "super") != Verdict::Allow {
                asked.push((n, i));
            }
        }
    }
    assert!(asked.is_empty(), "{asked:?}");
    b.no_cards();
}

#[test]
fn real_access_next_to_a_guide_still_creates_a_card_each_time() {
    let b = Work::talk();
    for n in [1, 3100] {
        let note = format!("python3 - <<'PY'\nfrom pathlib import Path\nPath('guide.md').write_text('''{}''')", "안내 ".repeat(n));
        for (i, cmd) in [
            format!("{note}\nopen('my server.key')\nPY"),
            format!("{note}\nPY\ncat 'server (1).pem'"),
            format!("cat <<'END' > 'server (1).pem'\n{}\nEND", "안내 ".repeat(n)),
            format!("cat <<'END' > guide.md\n{}\nEND\ncat 'server (1).pem'", "안내 ".repeat(n)),
            format!("{note}\nPY").replace("guide.md", "/Google/Chrome/User Data/guide.md"),
            format!("{note}\nPY").replace("write_text('''", "write_text(open('server (2).key').read() + '''"),
            format!("{note}\nPY").replace("write_text('''", "write_text(f'''{{open('my server.key')}}"),
            format!("{note}\nPY").replace("write_text('''", "write_text('''안내''' + open('my server.key').read() + '''"),
            format!("{note}\nPY").replace("write_text('''", "write_text('''안내\nPY\ncat 'my server.key'\n"),
            format!("python3 - <<'END'\n# {}\nnote = '''my server.key'''\nprint(open(note).read())\nEND", "안내 ".repeat(n)),
        ]
        .iter()
        .enumerate()
        {
            for _ in 0..2 {
                assert!(b.secret("Bash", &json!({"command": cmd})), "{n} {i}");
            }
        }
    }
}

#[test]
fn thread_and_result_are_read_through_the_existing_routes() {
    let b = Work::new();
    let s = b.plop.store();
    let j = b.job;
    let t = crate::threads::open(s, Some("sample"), "확인할 대화");
    let line = s.add_talk("me", "여기까지만 확인", true, json!({}));
    crate::threads::attach(s, "talk", line, t);
    crate::threads::attach(s, "job", j, t);
    s.update_job_quiet(j, json!({"result_text": "시험 결과", "summary": "시험 요약"}));
    for _ in 0..2 {
        assert_eq!(b.get("/threads?project=sample")["threads"][0]["id"], t);
        assert_eq!(b.get(&format!("/threads?job={j}"))["threads"][0]["id"], t);
        assert!(b.get(&format!("/threads/{t}"))["items"].to_string().contains("여기까지만 확인"));
        let detail = b.get(&format!("/jobs/{j}"));
        assert_eq!(detail["job"]["result_text"], "시험 결과");
        assert_eq!(detail["job"]["result"]["summary"], "시험 요약");
        assert_eq!(b.get(&format!("/permissions/log?job={j}"))["rows"][0]["job"], j);
    }
    b.no_cards();
}

#[test]
fn repeated_record_lookups_need_no_card() {
    let b = Work::new();
    let queries = [
        "SELECT id, job_id, kind, status, created FROM asks WHERE status='pending' ORDER BY id DESC LIMIT 10",
        "select count(*) from asks where job_id=5;",
        "select id, project, title, updated from threads where archived_at is null order by updated desc limit 20",
        "select thread from thread_items where kind='job' and ref=5",
        "select result_text from jobs where id=5",
        "select id, title, status, summary, substr(result_text, 1, 500) from jobs where id = 6",
    ];
    for cmd in queries.iter().flat_map(|q| [sql(q), python(q)]) {
        for _ in 0..2 {
            assert_eq!(b.run(&cmd, "super"), Verdict::Allow, "{cmd}");
        }
    }
    let inline = format!(
        r#"python3 -I -c 'import sqlite3; db=sqlite3.connect("file:{DB}?mode=ro", uri=True); print(db.execute("select status from jobs where id=?", (5,)).fetchall())'"#
    );
    assert_eq!(b.run(&inline, "super"), Verdict::Allow);
    b.no_cards();
}

#[test]
fn spacing_between_the_same_read_only_arguments_does_not_raise_cards() {
    let b = Work::talk();
    let q = "select status from jobs where id=5";
    let s = sql(q);
    let inline = format!(r#"'import sqlite3; c=sqlite3.connect("file:{DB}?mode=ro", uri=True); print(c.execute("{q}").fetchone())'"#);
    let mut asked = vec![];
    for cmd in [
        s.replace("-readonly -json", "-readonly  -json"),
        s.replace("sqlite3 ", "sqlite3\t  "),
        s.replace("-json ", "-json  \t"),
        s.replace("\" \"", "\"   \""),
        format!("/usr/bin/sqlite3  -header\t-readonly  '{DB}'\t'{q}'"),
        format!("python3  -c\t {inline}"),
        format!("/usr/bin/python3  -I\t -c   {inline}"),
        python(q).replace("python3 - <<", "python3  -\t <<"),
        python(q).replace("python3 - <<'PY'", "python3\t-I  -  <<  'PY'  "),
    ] {
        for _ in 0..2 {
            match b.run(&cmd, "super") {
                Verdict::Allow => {}
                Verdict::Ask(id) => {
                    assert!(b.plop.store().decide(id, true, None));
                    asked.push(cmd.clone());
                }
                v => panic!("{cmd}: {v:?}"),
            }
        }
    }
    assert!(asked.is_empty(), "다시 물은 조회: {asked:#?}");
    b.no_cards();
}

#[test]
fn spacing_cannot_hide_changes_to_a_record_query() {
    let b = Work::talk();
    let q = "select status from jobs where id=5";
    let s = sql(q).replace("-readonly ", "-readonly   ");
    let py = python(q).replace("python3 - ", "python3  -\t ");
    let inline = format!(r#"python3  -I  -c  'import sqlite3; c=sqlite3.connect("file:{DB}?mode=ro", uri=True); print(c.execute("{q}").fetchone())'"#);
    for cmd in [
        s.replace("-readonly", "-header"),
        s.replace("-json", "-cmd  '.dump'"),
        s.replace("Application Support", "Application  Support"),
        s.replace("-json", "\n-json"),
        s.replace(q, "select tool_input from asks where id=5"),
        format!("{s}  ;  cat .env"),
        py.replace("mode=ro", "mode=rw"),
        py.replace("<<'PY'", "<<  PY"),
        py.replace("<<'PY'", "<<'PY' > '저장 (1).txt'"),
        py.replace("Application Support", "Application  Support"),
        py.replace("print(", "print(open('other').read())\nprint("),
        format!("{py}\ncat .env"),
        inline.replace(q, "select v from kv"),
        inline.replace("mode=ro", "mode=rw"),
        format!("{inline}  extra"),
    ] {
        assert!(matches!(b.run(&cmd, "super"), Verdict::Ask(_)), "{cmd}");
    }
    for cmd in [s, py, inline] {
        assert!(matches!(b.run(&cmd, "auto"), Verdict::Deny(_)));
    }
}

#[test]
fn record_queries_cannot_expose_other_data_or_run_extra_steps() {
    let b = Work::talk();
    for q in [
        "select * from jobs where id=7",
        "select title from threads",
        "select id, title from jobs order by id limit 101",
        "select result_text from jobs",
        "select text from talk where id=2",
        "select tool_input from asks where id=4",
        "select v from kv",
        "select id from jobs where raw='a'",
        "select id from jobs union select v from kv",
        "select id from jobs where id=(select v from kv)",
        "select readfile('/tmp/data') from jobs",
        "select id from jobs; select v from kv",
        "select id from jobs; update jobs set status='done'",
        "select id from jobs -- limit 1",
    ] {
        for cmd in [sql(q), python(q)] {
            assert!(matches!(b.run(&cmd, "super"), Verdict::Ask(_)), "{cmd}");
        }
    }
    let q = "select status from jobs where id=1";
    let (s, py) = (sql(q), python(q));
    for cmd in [
        s.replace("-readonly ", ""),
        s.replace(DB, "/tmp/plop.db"),
        s.replace(" -json", " -cmd '.dump'"),
        s.replace("sqlite3", "./sqlite3"),
        format!("{s} | sh"),
        format!("{s} > /tmp/notes"),
        format!("{s}; cat ~/.ssh/id_rsa"),
        py.replace("mode=ro", "mode=rw"),
        py.replace("uri=True", "uri=False"),
        py.replace("file:", "file:/tmp/../"),
        py.replace("mode=ro", "mode=ro&vfs=other"),
        py.replace("print(", "print(open('other').read())\nprint("),
        py.replace("print(", "print('other')\nprint("),
        py.replace("<<'PY'", "<<PY"),
        format!("{py}\ncat .env"),
    ] {
        assert!(matches!(b.run(&cmd, "super"), Verdict::Ask(_)), "{cmd}");
    }
    for cmd in [s, py] {
        assert!(matches!(b.run(&cmd, "auto"), Verdict::Deny(_)));
    }
}

#[test]
fn looking_for_apple_tools_never_replays_an_upload_approval() {
    let b = Work::new();
    for cmd in [
        "command -v asc; command -v fastlane; command -v agent-desktop; ls build",
        "git status -sb; git log -1 --oneline; command -v fastlane",
        "xcrun altool --help 2>&1 | grep -E 'create-app|app-record' | head -20; xcodebuild -help 2>&1 | grep register",
        "xcrun devicectl help device install app | head -45",
    ] {
        assert!(matches!(b.run(cmd, "super"), Verdict::Allow), "{cmd}");
    }
    b.no_cards();
    for cmd in [
        "command -v fastlane && fastlane beta",
        "xcrun altool --help; xcrun altool --upload-app -f app.ipa",
        "bash /Users/me/Library/Caches/plop/tools/newapp/newapp.sh testflight .",
    ] {
        let Verdict::Deny(msg) = b.run(&format!("cd /Users/me/app && {cmd}"), "super") else { panic!("{cmd}") };
        assert!(msg.contains("적어 두었"), "{msg}");
        b.no_cards();
    }
    let Verdict::Deny(msg) = b.run("cd /Users/me/app && xcrun devicectl device install app --device 1234 My.app", "super") else { panic!("install") };
    assert!(msg.contains("적어 두었"), "{msg}");
    assert!(b.plop.store().get(&format!("lastask:{}", b.job)).to_string().contains("설치"));
}

#[test]
fn inspecting_script_cases_under_super_is_not_an_admin_change() {
    let b = Work::new();
    let tools = "/Users/me/Library/Caches/plop/tools/newapp";
    for cmd in [
        format!("cat CardPulse/ContentView.swift; sed -n '/^ *testflight)/,/^ *;;/p' {tools}/newapp.sh"),
        format!("cat {tools}/README.md; sed -n '/^ *install)/,/^ *;;/p' {tools}/newapp.sh"),
    ] {
        assert!(matches!(b.run(&cmd, "super"), Verdict::Allow), "{cmd}");
    }
    b.no_cards();
    let cmd = format!("cd /Users/me/app && sed -n '/^ *install)/,/^ *;;/p' {tools}/newapp.sh; xcrun altool --upload-app -f app.ipa");
    let Verdict::Deny(msg) = b.run(&cmd, "super") else { panic!("{cmd}") };
    assert!(msg.contains("적어 두었"), "{msg}");
    b.no_cards();
    for cmd in [format!("sed -n '/^ *install)/,/^ *;;/p' {tools}/newapp.sh; bash {tools}/newapp.sh install ."), "sed -n '/a;;b/,/end/p' ~/.ssh/id_rsa".into()] {
        let Verdict::Deny(msg) = b.run(&format!("cd /Users/me/app && {cmd}"), "super") else { panic!("{cmd}") };
        assert!(msg.contains("적어 두었"), "{msg}");
    }
    b.no_cards();
}

#[test]
fn apple_review_direct_attempts_wait_for_one_result_instead_of_install_permission() {
    let work = crate::result::files::tests::room();
    let b = Work::new();
    let s = b.plop.store();
    let image = work.join("작업실/drafts/비교.png");
    image::RgbImage::new(160, 332).save(&image).unwrap();
    let cmd = "cd /Users/me/app && bash /Users/me/Library/Caches/plop/tools/newapp/newapp.sh testflight .";
    for _ in 0..2 {
        let Verdict::Deny(msg) = b.run(cmd, "super") else { panic!("검토하기 전 실행 또는 중간 허용창") };
        assert!(msg.contains("적어 두었"), "{msg}");
        assert!(!msg.contains("사용자가 거절"));
        b.no_cards();
    }
    let report = json!({"show_files":[{"path":image,"caption":"소리와 진동 비교 화면"}]});
    s.update_job(b.job,json!({"status":"done","report":report,"summary":"이전 차례","result_text":"요약: 새 시험판을 만들었어요.\n바뀐 것: 효과음 세 가지에 진동을 맞췄어요. 소리와 진동을 따로 또는 함께 비교할 수 있어요."}));
    for _ in 0..2 {
        crate::lastask::settle(&b.plop.app, b.job);
    }
    let asks = s.q("SELECT * FROM asks WHERE status='pending' AND job_id=?", [b.job]);
    assert_eq!(asks.len(), 1);
    let a = &asks[0];
    let need = crate::turn::card::of(s, a);
    assert_eq!(need["text"], "TestFlight에 올릴까요?");
    assert!(need["line"].as_str().unwrap().starts_with("효과음 세 가지"), "{need}");
    assert_eq!(need["form"], "last");
    assert_eq!(need["release_review"], true);
    assert_eq!(need["items"].as_array().unwrap().len(), 1);
    assert_eq!(need["show"][0]["kind"], "image");
    assert_eq!(need["acts"][0]["label"], "올리기");
    assert_eq!(need["acts"][0]["call"]["body"]["after"], 5);
    assert_eq!(need["acts"][1]["write"], true);
    assert!(crate::lastask::refusal(&b.plop.app, a, &json!({"allow":true})).is_some());
    let yes = json!({"allow":true,"seen":true,"skip":[]});
    assert!(crate::lastask::refusal(&b.plop.app, a, &yes).is_none());
    image::RgbImage::new(120, 312).save(&image).unwrap();
    assert!(crate::lastask::refusal(&b.plop.app, a, &yes).is_some());
    assert_ne!(s.ask(a.i("id")).unwrap().s("status"), "allowed");
}

#[test]
fn apple_review_defers_real_submissions_and_not_local_inspection() {
    use crate::ship::review::Destination::*;
    let dest = |cmd: &str| crate::permissions::apple_upload("Bash", &json!({"command":cmd}), "/");
    for (cmd, wanted) in [
        ("bash tools/newapp.sh testflight .", Flight),
        ("cd /Users/me/project && ./newapp.sh testflight .", Flight),
        ("xcrun altool --upload-app -f current.ipa", Connect),
        ("xcodebuild -uploadToAppStore", Connect),
        ("bundle exec fastlane pilot upload", Flight),
        ("fastlane deliver", Store),
        ("asc publish appstore --app 56", Store),
        ("asc publish testflight --app 56", Flight),
        ("xcrun iTMSTransporter -m upload", Connect),
        ("bash newapp.sh testflight .; fastlane deliver", Multiple),
        ("bash newapp.sh testflight . && git push origin main", Multiple),
    ] {
        assert_eq!(dest(cmd), Some(wanted), "{cmd}");
    }
    for cmd in [
        "xcrun altool --help",
        "xcodebuild -archivePath a.xcarchive archive",
        "bash newapp.sh check .",
        "bash newapp.sh install .",
        "echo 'fastlane deliver'",
        "rg testflight tools/newapp.sh",
    ] {
        assert_eq!(dest(cmd), None, "{cmd}");
    }
}

#[test]
fn apple_review_stops_when_apple_registration_is_pending_or_proof_is_missing() {
    for (missed, blocked) in [
        ("", false),
        ("못 한 것: 애플의 최종 등록이 남아 시험판 배포와 실제 아이폰 진동 확인을 마치지 못했어요.", true),
        ("못 한 것: App Store Connect에 앱이 등록되지 않아 올리지 못했어요.", true),
    ] {
        let b = Work::new();
        let s = b.plop.store();
        let cmd = "cd /Users/me/app && bash newapp.sh testflight .";
        assert!(matches!(b.run(cmd, "super"), Verdict::Deny(_)));
        s.update_job(b.job, json!({"status":"done","summary":"소리를 바꿨어요.","result_text":format!("바뀐 것: 소리와 진동을 맞췄어요.\n{missed}")}));
        crate::lastask::settle(&b.plop.app, b.job);
        if blocked {
            b.no_cards();
            continue;
        }
        let pending = s.q("SELECT * FROM asks WHERE status='pending' AND job_id=?", [b.job]);
        assert_eq!(pending.len(), 1);
        let need = crate::turn::card::of(s, &pending[0]);
        assert_eq!(need["release_review"], true);
        assert!(!need["acts"].as_array().unwrap().iter().any(|a| a["call"]["body"]["allow"] == true), "{need}");
        assert!(crate::lastask::refusal(&b.plop.app, &pending[0], &json!({"allow":true,"seen":true,"skip":[]})).is_some());
    }
}

#[test]
fn apple_review_requires_the_current_changes_even_when_files_stay_the_same() {
    let _room = crate::result::files::tests::room();
    let b = Work::new();
    let s = b.plop.store();
    let cmd = "cd /Users/me/app && fastlane deliver";
    assert!(matches!(b.run(cmd, "super"), Verdict::Deny(_)));
    for side in ["전", "후"] {
        let p = crate::conf::drafts_dir().join(format!("플롭-{}-{side}-효과음.png", b.job));
        image::RgbImage::new(146, 313).save(&p).unwrap();
    }
    s.update_job(b.job, json!({"status":"done","result_text":"바뀐 것: 소리를 맞췄어요."}));
    crate::lastask::settle(&b.plop.app, b.job);
    let pending = s.q("SELECT * FROM asks WHERE status='pending' AND job_id=?", [b.job]);
    assert_eq!(pending.len(), 1);
    let a = &pending[0];
    let need = crate::turn::card::of(s, a);
    assert_eq!(need["text"], "App Store에 올릴까요?");
    assert_eq!(need["show"][0]["kind"], "pair");
    assert!(need["show"][0]["before"].is_string() && need["show"][0]["after"].is_string());
    let yes = json!({"allow":true,"seen":true,"skip":[]});
    assert!(crate::lastask::refusal(&b.plop.app, a, &yes).is_none());
    s.update_job(b.job, json!({"result_text":"바뀐 것: 전혀 다른 기능을 바꿨어요."}));
    assert!(crate::lastask::refusal(&b.plop.app, a, &yes).is_some());
    assert_eq!(s.ask(a.i("id")).unwrap().s("status"), "expired");
    let next = s.q("SELECT * FROM asks WHERE status='pending' AND job_id=?", [b.job]);
    assert_eq!(next.len(), 1);
    assert_ne!(a.i("id"), next[0].i("id"));
}

#[test]
fn apple_review_declared_script_keeps_the_declared_destination_and_one_action() {
    let work = crate::result::files::tests::room();
    let b = Work::new();
    let s = b.plop.store();
    let path = work.join("작업실/drafts/미리보기.png");
    image::RgbImage::new(153, 315).save(&path).unwrap();
    let text="요약: 새 화면을 만들었어요.\n바뀐 것: 진동을 세 가지로 나눴어요.\n올리기: 아이폰 TestFlight에 올리기\n올리기 명령: cd /Users/me/project && bash tested-version.sh";
    s.update_job(b.job, json!({"status":"done","result_text":text,"report":{"show_files":[{"path":path,"caption":"미리보기"}]}}));
    let j = s.job(b.job).unwrap();
    for _ in 0..2 {
        crate::lastask::ship(&b.plop.app, &j, text, "아이폰 TestFlight에 올리기", "");
    }
    crate::lastask::settle(&b.plop.app, b.job);
    let pending = s.q("SELECT * FROM asks WHERE status='pending' AND job_id=?", [b.job]);
    assert_eq!(pending.len(), 1);
    let need = crate::turn::card::of(s, &pending[0]);
    assert_eq!(need["text"], "TestFlight에 올릴까요?", "{need}");
    assert_eq!(need["release_review"], true);
    assert_eq!(need["items"].as_array().unwrap().len(), 1);
    assert_eq!(need["acts"][0]["id"], "apply");
    assert_eq!(need["line"], "진동을 세 가지로 나눴어요.");
}
