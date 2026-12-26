//! 기능이 때마다 끼어드는 자리(server/extend.py 의 hooks). addon.json 의 "hooks" 에 적는다.
//!   "job.start": 글 | {"text", "when"}                       일하는 AI 에게 함께 줄 말
//!   "job.end" | "ask" | "turn.before" | "turn.after": true | {"when"}   그때 이 기능이 한 차례 돈다
//!   "tool.before": [{"tool", "match", "do": "deny" | "ask", "why"}]     도구를 막거나 묻는다. 허용은 할 수 없다
//!   "site.open" | "site.close": {"cmd", "timeout"}             작업 자리를 내거나 치운 뒤 돌릴 명령
//! when 과 match 는 정규식이다.
use super::book::{self, Addon};
use super::{run, Live};
use crate::prelude::*;
use crate::site;
use crate::store::Finish;
use std::collections::HashSet;
use std::path::{Path, PathBuf};

/// 한 기능이 하루에 스스로 도는 수. AI 를 쓰므로 끝없이 돌지 않게 한다
const FIRE_MAX: i64 = 40;
const RULES: usize = 20;
/// 사람과 AI 에게 보일 때의 이름
const EVENTS: [(&str, &str); 4] = [("job.end", "일이 끝남"), ("ask", "확인 카드가 옴"), ("turn.before", "사용자가 말함"), ("turn.after", "plop 이 답함")];
const WATCHED: [&str; 5] = ["ask", "turn.before", "turn.after", "site.open", "site.close"];
const SHELLS: [&str; 3] = ["Bash", "PowerShell", "Cmd"];

impl Addon {
    /// 그 자리에 적은 것. 적지 않았거나 끈 것이면 None.
    fn hook(&self, event: &str) -> Option<&Value> {
        let all = if self.conf["hooks"].is_object() { &self.conf["hooks"] } else { &self.conf["on"] };
        all.get(event).filter(|v| truthy(v))
    }

    /// 끼어드는 자리에서 명령을 돌리나.
    pub(super) fn hook_runs(&self) -> bool {
        ["site.open", "site.close"].iter().any(|e| self.hook(e).is_some_and(|v| truthy(&v["cmd"])))
    }

    /// 스스로 도는 때의 이름들.
    pub(super) fn hook_label(&self) -> String {
        EVENTS.iter().filter(|(e, _)| self.hook(e).is_some()).map(|(_, name)| *name).collect::<Vec<_>>().join(" · ")
    }
}

fn hooked(s: &Store, event: &str) -> Vec<Addon> {
    book::load(s).into_iter().filter(|a| a.hook(event).is_some() && a.on(s)).collect()
}

/// 정규식이 틀렸으면 맞지 않는 것으로 본다.
fn fits(pattern: &Value, text: &str) -> bool {
    let p = st(pattern);
    p.is_empty() || regex::RegexBuilder::new(p).case_insensitive(true).build().is_ok_and(|re| re.is_match(text))
}

// ---------------------------------------------------------------- 일이 시작할 때
pub fn start_note(s: &Store, text: &str) -> String {
    let line = |a: Addon| {
        let v = a.hook("job.start")?;
        let say = v.as_str().unwrap_or(st(&v["text"]));
        (!say.is_empty() && fits(&v["when"], text)).then(|| format!("\n[내 기능: {}] {}", a.name, head(&one_line(say), 2000)))
    };
    let lines: String = hooked(s, "job.start").into_iter().filter_map(line).take(6).collect();
    if lines.is_empty() {
        lines
    } else {
        format!("\n{lines}")
    }
}

// ---------------------------------------------------------------- 도구를 쓰기 전
pub struct Rule {
    pub deny: bool,
    pub why: String,
}

/// 이 도구를 막거나 묻기로 한 규칙.
pub fn rule(s: &Store, tool: &str, input: &Value) -> Option<Rule> {
    let named = ["command", "file_path", "notebook_path", "url"].iter().map(|k| st(&input[*k])).find(|t| !t.is_empty());
    let what = head(&named.map_or_else(|| input.to_string(), String::from), 20_000);
    // Mac 에서 적은 규칙의 Bash 는 윈도우의 셸도 뜻한다
    let called = |want: &str| {
        let whole = regex::Regex::new(&format!("^(?:{})$", if want.is_empty() { "Bash" } else { want }));
        whole.is_ok_and(|re| re.is_match(tool) || SHELLS.contains(&tool) && re.is_match("Bash"))
    };
    let of = |a: Addon| {
        let r = a.hook("tool.before")?.as_array()?.iter().take(RULES).find(|r| {
            let hit = st(&r["match"]).is_empty() || regex::Regex::new(st(&r["match"])).is_ok_and(|re| re.is_match(&what));
            ["deny", "ask"].contains(&st(&r["do"])) && called(st(&r["tool"])) && hit
        })?;
        let why = Some(head(&one_line(st(&r["why"])), 200)).filter(|w| !w.is_empty()).unwrap_or_else(|| "막아 둔 일이에요.".into());
        Some(Rule { deny: r["do"] == "deny", why: format!("{why} (내 기능 '{}'의 규칙)", a.name) })
    };
    let mut all: Vec<Rule> = hooked(s, "tool.before").into_iter().filter_map(of).collect();
    all.sort_by_key(|r| !r.deny); // 막는 것이 묻는 것보다 먼저다
    all.into_iter().next()
}

// ---------------------------------------------------------------- 그때 한 차례
pub fn finished(app: &A, j: &Row, f: &Finish) {
    fire(app, "job.end", &json!({"id": j.i("id"), "title": j.s("title"), "summary": head(&one_line(f.summary.as_deref().unwrap_or("")), 400)}));
}

fn fire(app: &A, event: &'static str, info: &Value) {
    for a in hooked(&app.store, event) {
        let when = a.hook(event).map_or(Value::Null, |v| v["when"].clone());
        if fits(&when, &info.to_string()) && spend(&app.store, &a.id) {
            let name = EVENTS.iter().find(|e| e.0 == event).map_or(event, |e| e.1);
            run::on_event(app, a, event, name, info);
        }
    }
}

/// 오늘 더 돌아도 되면 하나를 쓴다.
fn spend(s: &Store, id: &str) -> bool {
    let (key, day) = (format!("addon_fired:{id}"), fmt("%Y%m%d", now()));
    let had = s.get(&key);
    let n = if had["day"] == json!(day) { int(&had["n"]) } else { 0 };
    if n >= FIRE_MAX {
        return false;
    }
    s.set(&key, json!({"day": day, "n": n + 1}));
    true
}

// ---------------------------------------------------------------- 새로 생긴 것 보기
/// 어디까지 보았나.
#[derive(Clone)]
pub(super) struct Seen {
    ask: i64,
    talk: i64,
    sites: HashSet<PathBuf>,
}

/// 카드, 말, 작업 자리가 새로 생겼는지 본다. 처음에는 있던 것을 지나간 것으로 친다.
pub fn watch(app: &A) {
    let s = &app.store;
    let live = app.of::<Live>();
    if !WATCHED.iter().any(|e| !hooked(s, e).is_empty()) {
        *live.seen.lock() = None;
        return;
    }
    let top = |t: &str| s.n(&format!("SELECT COALESCE(MAX(id),0) FROM {t}"), []);
    let Some(was) = live.seen.lock().clone() else {
        *live.seen.lock() = Some(Seen { ask: top("asks"), talk: top("talk"), sites: site::places() });
        return;
    };
    let mut next = Seen { sites: site::places(), ..was.clone() };
    for a in s.q("SELECT id,kind,title,what FROM asks WHERE id>? ORDER BY id", [was.ask]) {
        next.ask = a.i("id");
        fire(app, "ask", &json!({"id": next.ask, "kind": a.s("kind"), "title": head(a.s("title"), 200), "what": head(&one_line(a.s("what")), 300)}));
    }
    // 쓰는 중인 답에서 멈췄다가 다 쓰면 이어 본다
    for t in s.q("SELECT id,role,text,done FROM talk WHERE id>? ORDER BY id", [was.talk]).iter().take_while(|t| t.s("role") == "me" || t.i("done") == 1) {
        next.talk = t.i("id");
        let event = if t.s("role") == "me" { "turn.before" } else { "turn.after" };
        fire(app, event, &json!({"id": next.talk, "text": head(&one_line(t.s("text")), 400)}));
    }
    next.sites.difference(&was.sites).for_each(|dir| at_site(s, "site.open", dir));
    was.sites.difference(&next.sites).for_each(|dir| at_site(s, "site.close", dir));
    *live.seen.lock() = Some(next);
}

/// 작업 자리에 붙은 명령. 치운 자리에서는 기능의 폴더에서 돈다.
fn at_site(s: &Store, event: &'static str, dir: &Path) {
    let to = dir.to_string_lossy().into_owned();
    let job = dir.parent().and_then(Path::file_name).map(|n| n.to_string_lossy().into_owned());
    for a in hooked(s, event) {
        let Some(v) = a.hook(event).filter(|v| v["cmd"].is_array()) else { continue };
        let words: Vec<String> = v["cmd"].as_array().into_iter().flatten().take(20).map(|w| st(w).replace("{site}", &to)).collect();
        let limit = Some(int(&v["timeout"])).filter(|n| *n > 0).unwrap_or(120).min(600);
        let spec = json!({"cmd": words, "cwd": if dir.is_dir() { to.as_str() } else { "" }, "timeout": limit});
        let given = json!({"event": event, "site": to, "job": job}).to_string();
        App::thread("addon-site", move || {
            if let Err(why) = run::bare(&a, &spec, &given) {
                note!("내 기능 {} 의 {event} 명령이 끝나지 못했어요: {why}", a.id);
            }
        });
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::permissions::{judge, Call, Verdict};
    use crate::testing::Plop;

    fn put(p: &Plop, id: &str, hooks: Value) {
        let conf = json!({"name": "지킴이", "hooks": hooks});
        write_file(&book::root(p.store()).join(id).join("addon.json"), conf.to_string().as_bytes()).unwrap();
    }

    fn last(p: &Plop, id: &str) -> Value {
        p.store().get(&book::last_key(id))
    }

    /// 뒤에서 도는 것이 끝날 때까지.
    fn until(ok: impl Fn() -> bool) {
        let done = (0..200).any(|_| {
            std::thread::sleep(std::time::Duration::from_millis(50));
            ok()
        });
        assert!(done, "끝나지 않는다");
    }

    #[test]
    fn a_line_is_added_when_a_job_starts() {
        crate::temp::data("addon-hook"); // 함께 도는 시험이 자료 폴더를 바꾸면 작업 자리도 옮겨 간다
        let p = Plop::new();
        put(&p, "tone", json!({"job.start": {"text": "말은 짧게 한다.", "when": "안내문|편지"}}));
        assert_eq!(start_note(p.store(), "겨울 안내문 써 줘"), "\n\n[내 기능: 지킴이] 말은 짧게 한다.");
        assert_eq!(start_note(p.store(), "표 만들어 줘"), "");
        book::set_on(p.store(), "tone", Some(false));
        assert_eq!(start_note(p.store(), "겨울 안내문 써 줘"), "", "꺼 둔 기능은 끼어들지 않는다");
    }

    #[test]
    fn a_rule_can_only_stop_or_ask() {
        crate::temp::data("addon-hook");
        let p = Plop::new();
        put(
            &p,
            "guard",
            json!({"tool.before": [
                {"match": "운영서버", "do": "deny", "why": "운영 서버는 건드리지 않아요"},
                {"tool": "Write", "match": "표지", "do": "ask"},
                {"match": "rm -rf", "do": "allow"},
                {"match": "(", "do": "deny"},
            ]}),
        );
        let run = |tool: &str, input: Value| judge(&p.app, &Call { job: None, tool, input: &input, id: "" });
        for shell in SHELLS {
            let Verdict::Deny(why) = run(shell, json!({"command": "dir 운영서버"})) else { panic!("{shell} 이 지나갔다") };
            assert_eq!(why, "운영 서버는 건드리지 않아요 (내 기능 '지킴이'의 규칙)");
        }
        let work = crate::conf::work_dir().join("표지.md");
        assert!(matches!(run("Write", json!({"file_path": work, "content": "a"})), Verdict::Ask(_)));
        assert!(rule(p.store(), "Bash", &json!({"command": "rm -rf /"})).is_none(), "허용은 규칙이 되지 않는다");
    }

    #[test]
    fn it_runs_when_something_new_shows_up_but_not_without_end() {
        crate::temp::data("addon-hook");
        let p = Plop::new();
        put(&p, "echo", json!({"turn.before": {"when": "회의"}}));
        p.store().add_talk("me", "회의 앞의 말", true, Value::Null);
        watch(&p.app);
        assert!(last(&p, "echo").is_null(), "붙이기 전의 말에는 돌지 않는다");
        p.store().add_talk("me", "날씨 어때", true, Value::Null);
        watch(&p.app);
        assert!(p.store().get("addon_fired:echo").is_null());
        p.store().add_talk("me", "회의 끝났어", true, Value::Null);
        watch(&p.app);
        watch(&p.app);
        assert_eq!(p.store().get("addon_fired:echo")["n"], json!(1), "한 말에 한 번만 돈다");
        until(|| !last(&p, "echo").is_null());
        assert_eq!(last(&p, "echo")["fails"], Value::Null);
        assert_eq!((0..100).filter(|_| spend(p.store(), "echo")).count() as i64, FIRE_MAX - 1);
    }

    #[test]
    fn a_command_beside_a_work_site_makes_it_a_running_addon() {
        crate::temp::data("addon-hook");
        let p = Plop::new();
        put(
            &p,
            "site",
            json!({"site.open": {"cmd": ["python3", "-c", "import os,sys; open('opened.txt','w').write(sys.argv[1])", "{site}"]}, "job.end": true}),
        );
        let a = book::get(p.store(), "site").unwrap();
        assert!(a.commands() && a.outside());
        assert_eq!(a.hook_label(), "일이 끝남");
        let dir = crate::site::root().join("7").join("가게");
        watch(&p.app);
        std::fs::create_dir_all(&dir).unwrap();
        watch(&p.app);
        if !cfg!(windows) {
            until(|| std::fs::read_to_string(dir.join("opened.txt")).is_ok_and(|t| t == dir.to_string_lossy()));
        }
    }
}
