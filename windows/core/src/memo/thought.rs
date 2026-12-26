//! 메모를 따져 본 생각 하나(server/memo.py parse·_project·_no_line_ids). AI 가 준 JSON 을 다듬어 표의 think 칸에 적는 꼴로 만든다.
use super::card::thread_title;
use crate::engines::Outcome;
use crate::prelude::*;
use crate::threads::projects;
use regex::{Captures, Regex};
use std::sync::LazyLock;

const NEEDS: [&str; 5] = ["install", "pay", "send", "delete", "prod"];
/// 되돌릴 수 없거나 바깥에 닿는 걸음
static RISKY: LazyLock<Regex> = LazyLock::new(|| {
    Regex::new(r"(?i)설치|인스톨|install|결제|구매|구독|송금|이체|보내|전송|발송|게시|올리기|업로드|삭제|지우|배포|운영\s*서버|push|deploy")
        .expect("고정 정규식")
});

pub fn risky(step: &str) -> bool {
    RISKY.is_match(step)
}

#[derive(Clone, Debug, Default, PartialEq)]
pub struct Thought {
    pub title: String,
    pub gist: String,
    pub line: String,
    pub place: String,
    pub cost: String,
    pub block: String,
    pub step: String,
    pub act: String,
    /// 맡기면 받게 되는 것 한 문장
    pub gets: String,
    pub topic: String,
    pub ask: String,
    pub why: String,
    pub reply: String,
    pub project: String,
    thread: Option<i64>,
    small: bool,
    safe: bool,
    needs: Vec<String>,
    fit: i64,
    pub same: Vec<i64>,
    date: Option<String>,
    read: String,
    /// 요점 [{"t","d"}], 더 알아볼 만한 물음, 붙이는 도구의 이름
    pub points: Value,
    pub more: Value,
    pub install: String,
    /// 따져 본 AI
    pub by: String,
}

/// AI 의 답에서 생각을 꺼낸다. 알아볼 수 없으면 None.
pub fn read(out: &Outcome) -> Option<Thought> {
    let d = out.data.clone().filter(Value::is_object).or_else(|| {
        let (a, b) = (out.text.find('{')?, out.text.rfind('}')?);
        Some(parse(out.text.get(a..=b)?)).filter(Value::is_object)
    })?;
    // 모양은 맞는데 다른 것을 답한 것
    (d["line"].is_string() || d["gist"].is_string()).then(|| tidy(&d))
}

fn tidy(d: &Value) -> Thought {
    let text = |k: &str, most: usize| plain(&d[k], most);
    let whole = |v: &Value| v.as_i64().or_else(|| v.as_f64().map(|f| f as i64)).or_else(|| st(v).trim_start_matches(['L', '#']).parse().ok());
    let list = |k: &str| d[k].as_array().cloned().unwrap_or_default();
    static DATE: LazyLock<Regex> = LazyLock::new(|| Regex::new(r"^\d{4}-\d{2}-\d{2}$").expect("고정 정규식"));
    let none = ["null", "none", "없음"];
    Thought {
        title: text("title", 100),
        gist: text("gist", 500),
        line: text("line", 80),
        place: text("where", 60),
        cost: text("cost", 60),
        block: text("block", 120),
        step: text("step", 200),
        act: button(st(&d["act"])),
        gets: text("gets", 60),
        topic: text("topic", 30),
        ask: text("ask", 160),
        why: text("why", 160),
        reply: text("reply", 200),
        project: Some(text("project", 40)).filter(|p| !none.contains(&p.to_lowercase().as_str())).unwrap_or_default(),
        thread: whole(&d["thread"]),
        small: d["small"] == true,
        safe: d["safe"] == true,
        needs: list("needs").iter().map(st).filter(|n| NEEDS.contains(n)).map(String::from).collect(),
        fit: whole(&d["fit"]).unwrap_or(0).clamp(0, 100),
        same: list("same").iter().filter_map(whole).take(6).collect(),
        date: Some(st(&d["date"])).filter(|t| DATE.is_match(t)).map(String::from),
        read: Some(st(&d["read"])).filter(|r| ["all", "part", "none"].contains(r)).unwrap_or("all").into(),
        points: points(&d["points"]),
        more: questions(&d["more"]),
        install: text("install", 30),
        by: String::new(),
    }
}

/// 단추에 적을 이름. 링크의 글에서 올 수 있어 글자와 빈칸만 남긴다.
pub fn button(act: &str) -> String {
    let act: String = head(&one_line(act), 16).chars().filter(|c| c.is_alphanumeric() || " ·_".contains(*c)).collect();
    act.trim().into()
}

/// 요점 셋까지. 소제목이나 내용이 빈 것은 뺀다.
pub fn points(v: &Value) -> Value {
    let one = |p: &Value| Some(json!({"t": plain(&p["t"], 30), "d": plain(&p["d"], 200)})).filter(|p| truthy(&p["t"]) && truthy(&p["d"]));
    json!(v.as_array().into_iter().flatten().filter_map(one).take(3).collect::<Vec<_>>())
}

/// 더 알아볼 만한 물음 둘까지.
pub fn questions(v: &Value) -> Value {
    let all = v.as_array().into_iter().flatten().map(|q| plain(q, 60));
    json!(all.filter(|q| q.chars().count() >= 4).take(2).collect::<Vec<_>>())
}

impl Thought {
    /// 읽기는 했나.
    pub fn seen(&self) -> bool {
        self.read != "none"
    }

    /// 쓸 곳을 진짜 있는 프로젝트로 맞추고, 글에 새어 든 스레드 번호를 이름으로 바꾼다.
    pub fn settle_place(&mut self, s: &Store) {
        let named = Some(self.project.as_str()).filter(|p| !p.is_empty()).and_then(|p| projects::exact(s, p)).map(|r| r.s("name").to_string());
        let of_thread = |t: i64| s.one("SELECT project FROM threads WHERE id=? AND state!='hidden'", [t]).and_then(|r| r.os("project").map(String::from));
        self.project = named.or_else(|| self.thread.and_then(of_thread)).unwrap_or_default();
        if !self.needs.is_empty() || risky(&self.step) {
            self.safe = false;
        }
        if self.place.is_empty() {
            self.place = if self.project.is_empty() { "아직 없어요".into() } else { self.project.clone() };
        }
        for t in [
            &mut self.line,
            &mut self.gist,
            &mut self.place,
            &mut self.cost,
            &mut self.block,
            &mut self.step,
            &mut self.gets,
            &mut self.ask,
            &mut self.why,
            &mut self.reply,
        ] {
            *t = without_numbers(s, t);
        }
    }

    /// 표에 적는 꼴(칸 이름은 Mac 판과 같다).
    pub fn json(&self, at: f64) -> Value {
        let project = Some(&self.project).filter(|p| !p.is_empty());
        json!({"title": self.title, "gist": self.gist, "line": self.line, "where": self.place, "cost": self.cost, "block": self.block, "step": self.step,
            "act": self.act, "gets": self.gets, "topic": self.topic, "ask": self.ask, "why": self.why, "project": project, "thread": self.thread, "small": self.small,
            "safe": self.safe, "needs": self.needs, "fit": self.fit, "same": self.same, "date": self.date, "read": self.read,
            "points": self.points, "more": self.more, "install": self.install, "at": at, "by": self.by})
    }
}

/// "L12" 를 스레드 이름으로. 사람은 번호를 모른다.
fn without_numbers(s: &Store, text: &str) -> String {
    static WRAPPED: LazyLock<Regex> = LazyLock::new(|| Regex::new(r"\s*\((?:줄\s*)?L\d+(?:\s*줄)?\)").expect("고정 정규식"));
    static BARE: LazyLock<Regex> = LazyLock::new(|| Regex::new(r"(^|[^A-Za-z0-9])L(\d+)(?:\s*줄(?:(이|은|을|과|으로)(\s|[.,]|$))?|\b)").expect("고정 정규식"));
    let text = WRAPPED.replace_all(text, "");
    let name = |c: &Captures| {
        let title = c[2].parse().ok().and_then(|n| thread_title(s, n));
        let named = title.map_or("그 스레드".into(), |t| format!("'{}' 스레드", head(&one_line(&t), 24)));
        // "줄" 에 붙어 있던 조사를 받침 없는 "스레드" 에 맞춘다
        let tail = match c.get(3).map_or("", |m| m.as_str()) {
            "이" => "가",
            "은" => "는",
            "을" => "를",
            "과" => "와",
            "으로" => "로",
            _ => "",
        };
        format!("{}{named}{tail}{}", &c[1], c.get(4).map_or("", |m| m.as_str()))
    };
    BARE.replace_all(&text, name).into_owned()
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::store::memory_store;
    use crate::threads;

    fn said(text: &str) -> Option<Thought> {
        read(&Outcome { text: text.into(), ..Default::default() })
    }

    #[test]
    fn a_thought_is_read_even_with_words_around_it() {
        let t = said(r#"생각이에요. {"line":"여행에 쓸 만해요","fit":"88","small":true,"safe":true,"act":"<b>넣기</b>!","same":[3,"4"],"date":"2026-12-25","needs":["pay","x"]} 끝"#).unwrap();
        assert_eq!((t.fit, t.act.as_str(), t.same.as_slice(), t.needs.as_slice()), (88, "b넣기b", &[3, 4][..], &["pay".to_string()][..]));
        assert_eq!(said("모르겠어요"), None);
        assert_eq!(said(r#"{"items": []}"#), None, "다른 물음의 답");
    }

    #[test]
    fn a_place_is_a_real_project_and_numbers_become_names() {
        let s = memory_store();
        let project = threads::project(&s, "여행", true);
        let t = threads::open(&s, project.as_deref(), "제주 길");
        let mut th =
            said(&format!(r#"{{"line":"L{t} 줄에 쓸 수 있어요 (L{t})","project":"없는 것","thread":{t},"step":"표 사서 보내기","safe":true}}"#)).unwrap();
        th.settle_place(&s);
        assert_eq!((th.project.as_str(), th.place.as_str(), th.line.as_str()), ("여행", "여행", "'제주 길' 스레드에 쓸 수 있어요"));
        assert!(!th.safe, "바깥으로 보내는 걸음은 되돌릴 수 없다");
        assert_eq!(without_numbers(&s, &format!("L{t} 줄이 닿고 L{t} 줄을 봤어요")), "'제주 길' 스레드가 닿고 '제주 길' 스레드를 봤어요");
    }
}
