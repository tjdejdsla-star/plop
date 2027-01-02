//! 터미널에서 쓰는 plop(server/tools/plop). 켜져 있는 plop 에 말을 전하고 답을 글이나 JSON 으로 보여 준다.
//! 끝 번호: 0 됨, 1 안 됨, 2 사람의 답이 필요함, 124 기다리는 시간이 다 됨
use super::line::{fail, Fail, Plop};
use crate::util::*;
use crate::{i18n, os, workfolders};
use regex::Regex;
use serde_json::{json, Value};
use std::io::Write;
use std::path::Path;
use std::time::{Duration, Instant};

/// 쓰는 법과 하는 일.
const HELP: [(&str, &str); 13] = [
    ("plop \"할 일\" [--project 이름]", "맡기기. 일 번호가 나와요"),
    ("plop \"이 폴더 …\"", "지금 폴더에서 맡기기"),
    ("plop followup 번호 \"말\"", "그 일에 이어 말하기"),
    ("plop wait 번호 [--timeout 초]", "끝날 때까지 기다리기. 끝나면 0, 사람 답이 필요하면 2"),
    ("plop ls [--all]", "하는 일 보기"),
    ("plop show 번호", "일의 결과 보기"),
    ("plop logs 번호 [-f] [--filter 글]", "일이 낸 글 보기"),
    ("plop stop 번호 | --all", "일 멈추기"),
    ("plop rm 번호 [--force]", "그 일의 스레드 지우기"),
    ("plop open 번호 | 폴더", "plop 에서 열기"),
    ("plop pair", "아이폰 연결하기"),
    ("plop status", "켜져 있는지 보기"),
    ("… --json", "JSON 으로 답하기"),
];
const ACTIVE: [&str; 3] = ["planning", "queued", "running"];
/// 서버가 한 번에 붙잡는 최대(120초)보다 조금 짧게.
const HOLD: u64 = 110;
/// 여러 곳을 찾거나 읽고 오는 데 드는 가장 긴 시간.
const SEEK: u64 = 300;

type Done = Result<i32, Fail>;

struct Cli {
    plop: Plop,
    json: bool,
}

/// 명령에 붙은 말. 읽은 것은 뺀다.
struct Args(Vec<String>);

impl Args {
    fn flag(&mut self, name: &str) -> bool {
        let at = self.0.iter().position(|a| a == name);
        at.map(|i| self.0.remove(i)).is_some()
    }

    fn value(&mut self, name: &str) -> Result<Option<String>, Fail> {
        match self.0.iter().position(|a| a == name) {
            None => Ok(None),
            Some(i) if i + 1 < self.0.len() => Ok(self.0.drain(i..i + 2).nth(1)),
            Some(_) => fail(format!("{name} 다음에 값을 주세요.")),
        }
    }

    fn number(&mut self) -> Result<i64, Fail> {
        match self.0.first().and_then(|a| a.trim_start_matches('#').parse().ok()) {
            Some(n) => {
                self.0.remove(0);
                Ok(n)
            }
            None => fail("일 번호를 주세요."),
        }
    }

    /// 맡길 글. 잘못 친 옵션(--version, --projct)이 할 일이 되어 AI 에게 가지 않게, 홀로 선 옵션은 받지 않는다.
    fn text(&self) -> Result<String, Fail> {
        let option = |a: &&String| {
            let name = a.trim_start_matches('-');
            name.len() < a.len() && name.starts_with(|c: char| c.is_ascii_alphabetic()) && !name.contains(char::is_whitespace)
        };
        match self.0.iter().find(option) {
            Some(a) => fail(format!("모르는 옵션이에요: {a} · 할 일이면 따옴표로 묶어 주세요.")),
            None => Ok(self.0.join(" ").trim().to_string()),
        }
    }
}

/// 상태를 부르는 말.
fn status(s: &str) -> String {
    let names = [("planning", "나누는 중"), ("queued", "기다림"), ("running", "하는 중"), ("done", "끝남"), ("failed", "실패"), ("canceled", "취소됨")];
    names.iter().find(|(k, _)| *k == s).map_or_else(|| s.into(), |(_, v)| t(v))
}

pub fn main() -> i32 {
    let mut args = Args(std::env::args_os().skip(1).map(|a| a.to_string_lossy().into_owned()).collect());
    if args.flag("--unlink") {
        // 설치 파일이 plop 을 지울 때 부른다
        return std::env::current_exe().and_then(|exe| os::command::set(&exe, false)).is_err() as i32;
    }
    let cli = Cli { json: args.flag("--json"), plop: Plop::find() };
    cli.run(args).unwrap_or_else(|f| {
        if cli.json {
            print(&json!({"error": f.msg, "status": f.status}).to_string());
        } else {
            let _ = writeln!(std::io::stderr(), "{}", t(&f.msg));
        }
        1
    })
}

/// 우리가 하는 말을 쓰는 사람의 언어로. 일의 제목과 결과는 옮기지 않고 그대로 보인다.
fn t(s: &str) -> String {
    i18n::note(s)
}

fn help() {
    let wide = |s: &str| s.chars().map(|c| 1 + (c >= '\u{1100}') as usize).sum::<usize>();
    for (usage, does) in HELP {
        let usage = t(usage);
        print(&format!("{usage}{}{}", " ".repeat(36usize.saturating_sub(wide(&usage))), t(does)));
    }
}

fn print(text: &str) {
    // 받는 쪽(head 같은 것)이 먼저 끝나면 더 할 일이 없다
    if writeln!(std::io::stdout(), "{text}").is_err() {
        std::process::exit(0);
    }
}

impl Cli {
    fn run(&self, mut args: Args) -> Done {
        let first = args.0.first().cloned().unwrap_or_default();
        let known: Option<fn(&Cli, Args) -> Done> = match first.as_str() {
            "" | "help" | "-h" | "--help" => {
                help();
                return Ok(0);
            }
            "capture" => Some(Cli::capture),
            "followup" => Some(Cli::followup),
            "wait" => Some(Cli::wait),
            "ls" => Some(Cli::list),
            "show" => Some(Cli::show),
            "logs" => Some(Cli::logs),
            "stop" => Some(Cli::stop),
            "rm" => Some(Cli::remove),
            "open" => Some(Cli::open),
            "pair" => Some(|c, _| c.browse("/internal/link/page")),
            "status" => Some(|c, _| c.status()),
            "seek" => Some(Cli::seek),
            _ => None,
        };
        match known {
            Some(run) => {
                args.0.remove(0);
                run(self, args)
            }
            None if args.0.len() == 1 && first.contains(['/', '\\', '.']) && Path::new(&first).is_dir() => self.folder(Path::new(&first)),
            None => self.capture(args),
        }
    }

    /// JSON 이면 값을, 아니면 글을.
    fn say(&self, v: &Value, text: &str) {
        match self.json {
            true => print(&serde_json::to_string_pretty(v).unwrap_or_default()),
            false => print(text),
        }
    }

    /// 일하는 AI 의 조사(seek/). 그림을 둘 자리를 알게 지금 폴더도 보낸다.
    fn seek(&self, args: Args) -> Done {
        let here = std::env::current_dir().unwrap_or_default();
        let said = self.plop.post_for("/internal/seek", &json!({"args": args.0, "cwd": here.to_string_lossy()}), SEEK)?;
        print(st(&said["text"]));
        Ok(int(&said["code"]) as i32)
    }

    // ---------------------------------------------------------------- 맡기기
    fn capture(&self, mut args: Args) -> Done {
        let project = args.value("--project")?;
        let text = args.text()?;
        if text.is_empty() {
            return fail("맡길 내용을 입력해 주세요. 예: plop \"안내문 초안 써 줘\"");
        }
        let mut body = json!({"text": text, "mode": "task", "from": "hub"});
        let here = std::env::current_dir().ok().filter(|_| means_here(&text));
        if let Some(dir) = &here {
            let Some(row) = workfolders::row(dir) else { return fail(format!("이 폴더에서는 맡길 수 없어요: {}", dir.display())) };
            body["folder"] = row;
        }
        let mut out = self.plop.post("/capture", &body)?;
        let parts = out["parts"].as_array().cloned().unwrap_or_default();
        let ids: Vec<i64> = parts.iter().map(|p| int(&p["id"])).chain([int(&out["quick"]["job"])]).filter(|n| *n > 0).collect();
        let mut lines: Vec<String> = ids
            .iter()
            .map(|n| format!("{} {}", t(&format!("맡겼어요 · {n}번")), parts.iter().find(|p| int(&p["id"]) == *n).map_or("", |p| st(&p["title"]))))
            .collect();
        if ids.is_empty() {
            lines.push(t("맡겼지만 일 번호가 없어요(대화로 받았어요)."));
        } else if let Some(name) = &project {
            let moved = self.move_to(&ids, name)?;
            lines.push(match moved {
                true => t(&format!("프로젝트 '{name}' 에 넣었어요.")),
                false => t("스레드가 아직 만들어지지 않아 프로젝트에 넣지 못했어요. plop 화면에서 옮겨 주세요."),
            });
        }
        out["jobs"] = json!(ids);
        self.say(&out, &lines.join("\n"));
        Ok(0)
    }

    /// 일이 든 스레드를 그 프로젝트로. 스레드는 맡긴 뒤 조금 있다 만들어지기도 한다.
    fn move_to(&self, ids: &[i64], project: &str) -> Result<bool, Fail> {
        let mut all = true;
        for id in ids {
            match (0..15).find_map(|i| {
                std::thread::sleep(Duration::from_secs((i > 0) as u64));
                self.thread_of(*id).transpose()
            }) {
                Some(thread) => drop(self.plop.post(&format!("/threads/{}/move", thread?), &json!({"project": project}))?),
                None => all = false,
            }
        }
        Ok(all)
    }

    fn thread_of(&self, job: i64) -> Result<Option<i64>, Fail> {
        let w = self.plop.get(&format!("/cli/where?job={job}"))?;
        Ok(w["thread"].as_i64().filter(|_| w["found"] == true))
    }

    fn followup(&self, mut args: Args) -> Done {
        let (id, text) = (args.number()?, args.text()?);
        if text.is_empty() {
            return fail("이어 말할 글을 주세요.");
        }
        let j = self.job(id, "")?;
        if j["status"] == "done" {
            let out = self.plop.post(&format!("/jobs/{id}/followup"), &json!({"text": text}))?;
            self.say(&out, &t(&format!("{id}번에 이어서 맡겼어요.")));
            return Ok(0);
        }
        let Some(thread) = self.thread_of(id)? else {
            return fail(format!("{id}번은 아직 끝나지 않았고 스레드도 없어서 이어 말할 곳이 없어요."));
        };
        let out = self.plop.post("/capture", &json!({"text": text, "mode": "task", "from": "hub", "thread": thread}))?;
        self.say(&out, &t("같은 스레드에 맡겼어요."));
        Ok(0)
    }

    fn job(&self, id: i64, query: &str) -> Result<Value, Fail> {
        Ok(self.plop.get(&format!("/jobs/{id}{query}"))?["job"].take())
    }

    fn wait(&self, mut args: Args) -> Done {
        let limit = args.value("--timeout")?.and_then(|s| s.parse::<u64>().ok()).filter(|s| *s > 0).map(Duration::from_secs);
        let (id, began) = (args.number()?, Instant::now());
        loop {
            let left = limit.map_or(HOLD, |l| l.saturating_sub(began.elapsed()).as_secs().clamp(1, HOLD));
            let j = self.plop.wait(&format!("/jobs/{id}?wait={left}"), left)?["job"].take();
            let now = st(&j["status"]);
            let (code, text) = match now {
                "done" => (0, [t(&format!("{id}번 끝났어요")), st(&j["title"]).into()]),
                "failed" => (1, [t(&format!("{id}번은 하지 못했어요")), st(&j["error"]).into()]),
                "canceled" => (1, [t(&format!("{id}번은 취소됐어요")), String::new()]),
                _ if j["need"].is_object() => (2, [t(&format!("{id}번이 내 답을 기다려요")), st(&j["need"]["text"]).into()]),
                _ if limit.is_some_and(|l| began.elapsed() >= l) => (124, [t(&format!("{id}번은 아직 안 끝났어요")), t("기다리는 시간이 다 됐어요")]),
                _ => continue,
            };
            self.say(&j, text.join(" · ").trim_end_matches(" · "));
            return Ok(code);
        }
    }

    // ---------------------------------------------------------------- 보기
    fn list(&self, mut args: Args) -> Done {
        let all = args.flag("--all");
        let s = self.plop.get("/state")?;
        let pick = |v: &Value, keys: &[&str]| Value::Object(keys.iter().map(|k| (k.to_string(), v[*k].clone())).collect());
        let rows = |k: &str| s[k].as_array().cloned().unwrap_or_default();
        let jobs: Vec<Value> =
            rows("jobs").iter().filter(|j| all || st(&j["status"]) != "done").map(|j| pick(j, &["id", "status", "title", "waiting"])).collect();
        let done: Vec<Value> = rows("done").iter().filter(|_| all).take(20).map(|d| pick(d, &["id", "title", "at"])).collect();
        let row = |v: &Value, state: &str| {
            format!(
                "{:>5}  {state:<6} {}{}",
                int(&v["id"]),
                st(&v["title"]),
                if truthy(&v["waiting"]) { format!("  [{}]", t("내 답 기다림")) } else { String::new() }
            )
        };
        let mut lines: Vec<String> = jobs.iter().map(|j| row(j, &status(st(&j["status"])))).collect();
        lines.extend(done.iter().map(|d| row(d, &status("done"))));
        if lines.is_empty() {
            lines.push(t(if all { "맡긴 일이 없어요." } else { "하는 일이 없어요. 끝난 일까지 보려면 plop ls --all" }));
        }
        self.say(&json!({"jobs": jobs, "done": done}), &lines.join("\n"));
        Ok(0)
    }

    fn show(&self, mut args: Args) -> Done {
        let id = args.number()?;
        let j = self.job(id, "?need=1")?;
        let mut lines = vec![format!("#{id} {} · {}", st(&j["title"]), status(st(&j["status"])))];
        let sign = |s: &str| ["d", "r"].iter().position(|k| *k == s).map_or("·", |i| ["✓", "▸"][i]);
        lines.extend(j["plan"].as_array().into_iter().flatten().map(|p| format!("  {} {}", sign(st(&p["s"])), st(&p["t"]))));
        if j["need"].is_object() {
            lines.push(format!("{} · {}", t("내 답이 필요해요"), st(&j["need"]["text"])));
        }
        if !st(&j["error"]).is_empty() {
            lines.push(format!("{} · {}", t("문제"), head(st(&j["error"]), 300)));
        }
        let result = crate::result::lines::unmarked(st(&j["result_text"]));
        if !result.is_empty() {
            lines.push(format!("\n{}", head(result.trim(), 4000)));
        }
        self.say(&j, &lines.join("\n"));
        Ok(0)
    }

    fn logs(&self, mut args: Args) -> Done {
        let follow = args.flag("-f") | args.flag("--follow");
        let filter = url_part(&args.value("--filter")?.unwrap_or_default());
        let id = args.number()?;
        self.job(id, "")?; // 없는 일이면 여기서 끝난다
        let (mut from, mut seen) = (0, 0);
        loop {
            let hold = if follow { 25 } else { 0 };
            let r = self.plop.wait(&format!("/jobs/{id}/log?from={from}&filter={filter}&wait={hold}"), hold)?;
            let lines = r["lines"].as_array().cloned().unwrap_or_default();
            for l in &lines {
                print(&if self.json { json!({"line": l}).to_string() } else { st(l).to_string() });
            }
            seen += lines.len();
            let more = int(&r["next"]) > from;
            from = int(&r["next"]);
            if !more && !(follow && r["running"] == true) {
                break;
            }
        }
        if seen == 0 && !self.json {
            print(&t("남은 기록이 없어요."));
        }
        Ok(0)
    }

    // ---------------------------------------------------------------- 멈추기, 지우기, 열기
    fn stop(&self, mut args: Args) -> Done {
        let ids: Vec<i64> = if args.flag("--all") {
            let s = self.plop.get("/state")?;
            s["jobs"].as_array().into_iter().flatten().filter(|j| ACTIVE.contains(&st(&j["status"]))).map(|j| int(&j["id"])).collect()
        } else {
            vec![args.number()?]
        };
        let (mut done, mut lines, mut failed) = (vec![], vec![], json!({}));
        for id in ids {
            match self.plop.post(&format!("/jobs/{id}/cancel"), &json!({})) {
                Ok(_) => done.push(id),
                Err(f) => {
                    lines.push(format!("{} · {}", t(&format!("{id}번을 멈추지 못했어요")), f.msg));
                    failed[id.to_string()] = json!(f.msg);
                }
            }
        }
        if !done.is_empty() {
            lines.insert(0, format!("{} · {}", t("멈췄어요"), done.iter().map(|n| format!("#{n}")).collect::<Vec<_>>().join(", ")));
        }
        if lines.is_empty() {
            lines.push(t("멈출 일이 없어요."));
        }
        let code = (failed.as_object().is_some_and(|f| !f.is_empty())) as i32;
        self.say(&json!({"stopped": done, "failed": failed}), &lines.join("\n"));
        Ok(code)
    }

    fn remove(&self, mut args: Args) -> Done {
        let (force, is_thread) = (args.flag("--force"), args.flag("--thread"));
        let n = args.number()?;
        let thread = if is_thread { Some(n) } else { self.thread_of(n)? };
        let Some(thread) = thread else {
            return fail(format!("{n}번 일이 든 스레드를 찾지 못했어요. 스레드 번호라면 --thread 를 붙여 주세요."));
        };
        let out =
            self.plop.post(&format!("/threads/{thread}/delete"), &if force { json!({"force": true}) } else { json!({}) }).map_err(|f| match f.status {
                409 => Fail { msg: format!("{} {}", f.msg, t("그래도 지우려면 --force 를 붙여 주세요.")), ..f },
                _ => f,
            })?;
        self.say(&out, &t("삭제했어요 · 최근 삭제된 항목에서 30일 동안 복원할 수 있어요."));
        Ok(0)
    }

    fn open(&self, mut args: Args) -> Done {
        let Some(first) = args.0.first().cloned() else { return fail("열 폴더나 일 번호를 주세요.") };
        if Path::new(&first).is_dir() {
            return self.folder(Path::new(&first));
        }
        let id = args.number()?;
        self.job(id, "")?;
        self.window(&format!("job:{id}"))
    }

    /// 그 폴더에서 일한 스레드를 연다.
    fn folder(&self, dir: &Path) -> Done {
        let Some(path) = workfolders::row(dir).map(|r| st(&r["path"]).to_string()) else {
            return fail(format!("이 폴더에서는 맡길 수 없어요: {}", dir.display()));
        };
        let w = self.plop.get(&format!("/cli/where?path={}", url_part(&path)))?;
        match w["thread"].as_i64() {
            Some(t) => self.window(&format!("thread:{t}")),
            None => fail("이 폴더에서 한 일이 없어요. 맡기려면 그 폴더에서: plop \"이 폴더 …\""),
        }
    }

    /// plop 창에서 그 자리를 연다. 창이 없는 판이면 브라우저로.
    fn window(&self, spot: &str) -> Done {
        let app = std::env::current_exe().ok().and_then(|p| Some(p.parent()?.parent()?.join("plop.exe"))).filter(|p| p.is_file());
        // 창은 이 명령이 끝나도 남아야 해서 os::proc 로 띄우지 않는다
        match app {
            Some(app) if std::process::Command::new(&app).arg(format!("--open={spot}")).spawn().is_ok() => {
                self.say(&json!({"opened": spot}), &t("열었어요"));
                Ok(0)
            }
            _ => self.browse(&format!("/#open={spot}")),
        }
    }

    fn browse(&self, path: &str) -> Done {
        let url = format!("{}{path}", self.plop.url);
        let opened = os::open(&url).is_ok();
        self.say(&json!({"url": url, "opened": opened}), &format!("{} · {url}", t(if opened { "열었어요" } else { "이 주소를 열어 주세요" })));
        Ok(!opened as i32)
    }

    fn status(&self) -> Done {
        let health = match self.plop.get("/health") {
            Ok(h) => h,
            Err(f) => {
                self.say(&json!({"on": false, "url": self.plop.url}), &t(&f.msg));
                return Ok(1);
            }
        };
        let problems = self.plop.get("/state")?["problems"].take();
        let names: Vec<&str> = problems.as_array().into_iter().flatten().map(|p| st(&p["say"])).collect();
        let trouble = if names.is_empty() { t("문제 없음") } else { names.join("; ") };
        let version = st(&health["version"]);
        self.say(
            &json!({"on": true, "url": self.plop.url, "version": version, "problems": problems}),
            &format!("{} · {} · {version} · {trouble}", t("켜짐"), self.plop.url),
        );
        Ok(0)
    }
}

/// "이 폴더", "여기" 처럼 지금 서 있는 폴더를 가리키는 말인가.
fn means_here(text: &str) -> bool {
    Regex::new(r"(?i)(이|현재|지금) ?폴더|여기(에|서|를|의| |$)|\b(this|current) (folder|directory|repo)\b|\bhere\b").is_ok_and(|r| r.is_match(text))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn args(list: &[&str]) -> Args {
        Args(list.iter().map(|s| s.to_string()).collect())
    }

    #[test]
    fn flags_are_taken_out_of_the_words() {
        let mut a = args(&["12", "--timeout", "30", "색을", "바꿔 줘", "--force"]);
        assert!(a.flag("--force") && !a.flag("--force"));
        assert_eq!(a.value("--timeout").unwrap().as_deref(), Some("30"));
        assert_eq!((a.number().unwrap(), a.text().unwrap().as_str()), (12, "색을 바꿔 줘"));
        assert!(args(&["--project"]).value("--project").is_err());
        assert!(args(&["열둘"]).number().is_err());
        assert_eq!(args(&["#7"]).number().unwrap(), 7);
    }

    #[test]
    fn an_unknown_option_never_becomes_a_task() {
        for wrong in [&["--version"][..], &["-v"], &["안내문 써 줘", "--projct", "모임"]] {
            assert!(args(wrong).text().is_err(), "{wrong:?}");
        }
        for fine in [&["--force 가 뭐야"][..], &["3", "-", "1", "은?"], &["영하", "-3", "도"], &["안내문", "써", "줘"]] {
            assert!(args(fine).text().is_ok(), "{fine:?}");
        }
    }

    #[test]
    fn the_folder_goes_along_only_when_it_is_meant() {
        assert!(means_here("이 폴더 README 정리해 줘") && means_here("여기 테스트 고쳐 줘") && means_here("fix the tests in this repo"));
        assert!(!means_here("내일 날씨 알려 줘") && !means_here("여기저기 흩어진 메모 모아 줘") && !means_here("where is it"));
    }
}
