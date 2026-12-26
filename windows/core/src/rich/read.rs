//! 답에 적은 블록 읽기.
//!   ```곳      이름 | 한 줄 까닭 | 지도에서 찾을 이름
//!   ```카드    이름 | 한 줄 까닭 | 사진으로 찾을 이름
//!   ```일정    때 | 할 것 | 한 줄 | 지도에서 찾을 이름(인터넷에서 찾은 곳일 때만)
//!   ```비교    첫 줄 `| 가 | 나`(셋까지), 다음부터 `따질 것 | 가의 값 | 나의 값`
//!   ```숫자    값 | 무엇 | 한 줄
//!   ```차트    첫 줄 `제목 | 단위 | 종류 | 값의 이름…`, 다음부터 `이름 | 값…`. 종류와 고르는 법은 graph
//!   ```한눈에  도식. 종류와 적는 법은 glance
//! 바란 모양은 이름 뒤에 적는다: ```곳 목록
use super::{glance, graph, look, on};
use crate::result::plain;
use crate::util::{head, one_line, st};
use regex::{Captures, Regex};
use serde_json::{json, Value};
use std::sync::LazyLock;

/// 블록 하나에서 읽는 줄
const ROWS: usize = 12;
const POINTS: usize = 40;
/// 인터넷 주소 하나
pub(super) const URL: &str = r#"https?://[^\s<>()\[\]"'`]+"#;

macro_rules! rx {
    ($($name:ident = $pat:expr;)*) => { $(static $name: LazyLock<Regex> = LazyLock::new(|| Regex::new(&$pat).expect("고정 정규식"));)* };
}

rx! {
    FENCE = r"(?ms)^[ \t]*(?:```|~~~)[ \t]*(곳|장소|카드|일정|비교|숫자|차트|한눈에)(?:[ \t]+([^\n`]*?))?[ \t]*\n(.*?)(?:^[ \t]*(?:```|~~~)[ \t]*$|\z)";
    ITEM = r"^\s*(?:[-*+•]\s+|\d{1,2}[.)]\s+)";
    WEB = URL;
    NUMBER = r"[-+−–]?\d[\d,]*(?:\.\d+)?";
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum Kind {
    Place,
    Thing,
    Plan,
    Versus,
    Stat,
    Chart,
    Glance,
}

impl Kind {
    fn of(lang: &str) -> Option<Kind> {
        Some(match lang {
            "곳" | "장소" => Kind::Place,
            "카드" => Kind::Thing,
            "일정" => Kind::Plan,
            "비교" => Kind::Versus,
            "숫자" => Kind::Stat,
            "차트" => Kind::Chart,
            "한눈에" => Kind::Glance,
            _ => return None,
        })
    }

    fn name(self) -> &'static str {
        match self {
            Kind::Place => "place",
            Kind::Plan => "plan",
            _ => "thing",
        }
    }
}

/// 카드 하나. find 는 사진이나 지도에서 찾을 이름이고 화면에 보내지 않는다.
#[derive(Clone, Debug, Default, PartialEq)]
pub(super) struct Card {
    pub name: String,
    say: String,
    pub find: String,
    when: String,
    url: String,
}

impl Card {
    fn show(&self) -> Value {
        let mut out = json!({"name": self.name, "say": self.say});
        for (key, v) in [("when", &self.when), ("url", &self.url)] {
            if !v.is_empty() {
                out[key] = json!(v);
            }
        }
        out
    }

    /// 카드를 모르는 화면이 그릴 글 한 줄
    fn line(&self) -> String {
        let name = format!("**{}**", self.name);
        joined(&[&joined(&[&self.when, &name], " "), &self.say], ": ")
    }
}

fn joined(parts: &[&str], with: &str) -> String {
    parts.iter().filter(|p| !p.is_empty()).copied().collect::<Vec<_>>().join(with)
}

// ---------------------------------------------------------------- 줄과 칸
fn cells(line: &str) -> Vec<&str> {
    line.trim().trim_matches('|').split('|').map(str::trim).collect()
}

pub(super) fn plain(s: &str) -> String {
    one_line(&plain::inline(s, true))
}

/// 글이 있는 줄. 빈 줄과 표의 가름줄(|---|)은 뺀다.
pub(super) fn lines(body: &str) -> impl Iterator<Item = &str> {
    body.split('\n').filter(|l| l.contains(|c: char| !c.is_whitespace() && !"|-:".contains(c)))
}

fn cards(body: &str, plan: bool) -> Vec<Card> {
    let mut out: Vec<Card> = vec![];
    for line in lines(body) {
        let line = ITEM.replace(line, "");
        let mut cells = cells(&line);
        let when = if plan && cells.len() > 1 { plain(cells.remove(0)) } else { String::new() };
        let name = head(&plain(&WEB.replace_all(cells[0], "")), 60);
        if name.is_empty() || (!plan && out.iter().any(|c| c.name == name)) {
            continue;
        }
        let more = |i: usize| cells.get(i).map(|c| plain(&WEB.replace_all(c, ""))).unwrap_or_default();
        let find = Some(head(&more(2), 60)).filter(|f| !f.is_empty()).unwrap_or(if plan { String::new() } else { name.clone() });
        let url = WEB.find(&line).map(|m| m.as_str().to_string()).unwrap_or_default();
        out.push(Card { say: head(&more(1), 120), find, when: head(&when, 20), url, name });
    }
    out.truncate(ROWS);
    out
}

/// 견주는 표의 줄들. 첫 줄은 견주는 것의 이름이고, 그 첫 칸이 "사진" 이면 눈에 보이는 것이다. 견줄 것이 둘이 안 되면 None.
fn versus(body: &str) -> Option<Vec<Vec<String>>> {
    let mut rows: Vec<Vec<String>> = lines(body).map(|l| cells(&ITEM.replace(l, "")).into_iter().take(4).map(plain).collect()).collect();
    let bare = lines(body).next()?.trim().starts_with('|');
    if bare && rows.len() > 1 && rows[0].len() + 1 == rows[1].len() {
        rows[0].insert(0, String::new()); // 첫 칸을 비운 머리 줄
    }
    let width = rows[0].len();
    if rows.len() < 2 || width < 3 {
        return None;
    }
    rows.truncate(ROWS);
    rows.iter_mut().for_each(|r| r.resize(width, String::new()));
    Some(rows)
}

fn stats(body: &str) -> Vec<[String; 3]> {
    let of = |l: &str| {
        let line = ITEM.replace(l, "");
        let mut it = cells(&line).into_iter().map(plain);
        [24, 40, 80].map(|n| head(&it.next().unwrap_or_default(), n))
    };
    lines(body).map(of).filter(|[value, name, _]| !value.is_empty() && !name.is_empty()).take(4).collect()
}

// ---------------------------------------------------------------- 차트
/// graph 를 모르는 앱이 그릴 선과 막대.
struct Chart {
    title: String,
    unit: String,
    line: bool,
    names: Vec<String>,
    labels: Vec<String>,
    /// 이름마다 그 줄의 값들
    values: Vec<Vec<f64>>,
    hot: Option<usize>,
}

pub(super) fn number(s: &str) -> Option<f64> {
    NUMBER.find(s)?.as_str().replace(',', "").replace(['−', '–'], "-").parse().ok()
}

/// 그릴 값이 둘이 안 되면 None.
fn chart(body: &str) -> Option<Chart> {
    let mut rows = lines(body).map(cells).peekable();
    // 머리 줄을 빠뜨리고 곧바로 값을 적기도 한다
    let bare = rows.peek().is_some_and(|r| r.len() == 2 && NUMBER.find(r[1]).is_some_and(|m| m.len() == r[1].len()));
    let mut top = if bare { vec![] } else { rows.next()?.into_iter().map(plain).collect::<Vec<_>>() }.into_iter();
    let mut next = || top.next().unwrap_or_default();
    let (title, unit, style) = (next(), next(), next().to_lowercase());
    let names: Vec<String> = top.take(2).collect();
    let many = names.len().max(1);
    let (mut labels, mut values, mut hot) = (vec![], vec![], None);
    for r in rows.take(POINTS) {
        let Some(nums) = (1..=many).map(|i| r.get(i).and_then(|c| number(c))).collect::<Option<Vec<f64>>>() else { continue };
        if r[0].starts_with('*') && !r[0].starts_with("**") {
            hot = Some(labels.len());
        }
        labels.push(plain(r[0].trim_start_matches('*').trim()));
        values.push(nums);
    }
    let line = many > 1 || style.contains('선') || style.contains("line");
    (labels.len() > 1).then_some(Chart { title, unit, line, names, labels, values, hot })
}

impl Chart {
    fn show(&self) -> Value {
        let series = |i: usize| json!({"name": self.names.get(i).cloned().unwrap_or_default(), "values": self.values.iter().map(|v| v[i]).collect::<Vec<_>>()});
        let series: Vec<Value> = (0..self.names.len().max(1)).map(series).collect();
        let style = if self.line { "line" } else { "bar" };
        let mut out = json!({"style": style, "title": self.title, "unit": self.unit, "labels": self.labels, "series": series});
        if let Some(i) = self.hot {
            out["hot"] = json!(i);
        }
        out
    }
}

// ---------------------------------------------------------------- 글 덩이로
/// 글 덩이 하나. top 은 블록 첫 줄(```곳 목록). 여기서 아는 블록이 아니거나 읽을 수 없으면 None.
pub fn block(top: &str, body: &str) -> Option<Value> {
    let (lang, want) =
        top.trim().trim_start_matches(['`', '~']).trim().split_once(' ').map_or((top.trim_matches([' ', '\t', '`', '~']), ""), |(a, b)| (a, b.trim()));
    let mut out = match Kind::of(lang)? {
        Kind::Chart => {
            let (graph, rows) = graph::make(body, want);
            if graph.is_none() && (rows.len() < 3 || rows[0].len() < 2) {
                return None;
            }
            let plain = |g: &Value| g["form"] == "line" || g["form"] == "bar";
            let old = chart(body).filter(|c| c.labels.len() + 1 == rows.len() && graph.as_ref().is_some_and(plain));
            let mut out = json!({"t": "table", "rows": rows, "head": true});
            if let Some(g) = graph {
                out["graph"] = g;
            }
            if let Some(c) = old {
                out["chart"] = c.show();
            }
            out
        }
        Kind::Glance => glance::make(body, want)?,
        Kind::Versus => {
            let mut rows = versus(body)?;
            if rows[0][0] == "사진" {
                rows[0][0].clear();
            }
            let names: Vec<Value> = rows[0][1..].iter().map(|n| json!({"name": n})).collect();
            json!({"t": "table", "rows": rows, "head": true, "versus": names})
        }
        Kind::Stat => {
            let all = stats(body);
            let text = all.iter().map(|[v, n, say]| format!("**{v}** {}", joined(&[n, say], " · "))).collect::<Vec<_>>().join("\n");
            let show: Vec<Value> = all.iter().map(|[v, n, say]| json!({"value": v, "name": n, "say": say})).collect();
            (!all.is_empty()).then(|| json!({"t": "p", "text": text, "stat": show}))?
        }
        kind => return card_block(kind, want, body),
    };
    if !on() {
        ["graph", "glance", "chart", "versus", "stat"].iter().for_each(|k| drop(out.as_object_mut().and_then(|b| b.shift_remove(*k))));
    }
    Some(out)
}

fn card_block(kind: Kind, want: &str, body: &str) -> Option<Value> {
    let all = cards(body, kind == Kind::Plan);
    if all.is_empty() {
        return None;
    }
    let text = all.iter().map(|c| format!("· {}", c.line())).collect::<Vec<_>>().join("\n");
    if !on() {
        return Some(json!({"t": "p", "text": text}));
    }
    let items: Vec<Value> = all.iter().map(Card::show).collect();
    let ask = match want {
        "크게" => "big",
        "목록" => "list",
        "넘겨" => "flip",
        _ => "",
    };
    let shape = look::choose(kind.name(), ask, &items, true);
    let mut out = json!({"t": "cards", "kind": kind.name(), "items": items, "text": text, "look": shape});
    if !ask.is_empty() && kind != Kind::Plan {
        out["ask"] = json!(ask);
    }
    Some(out)
}

/// 블록을 모르는 자리(알림, 복사한 글, 옛 화면)에 갈 글: 카드는 목록으로, 차트와 견주기는 표로.
pub fn flatten(s: &str) -> String {
    if !s.contains("```") && !s.contains("~~~") {
        return s.into();
    }
    let one = |c: &Captures| {
        let top = format!("{} {}", &c[1], c.get(2).map_or("", |m| m.as_str()));
        let Some(b) = block(&top, &c[3]) else { return c[3].to_string() };
        if let Some(rows) = b["rows"].as_array() {
            let row = |r: &Value| format!("| {} |\n", r.as_array().into_iter().flatten().map(st).collect::<Vec<_>>().join(" | "));
            let bar = "---|".repeat(rows[0].as_array().map_or(0, Vec::len));
            return format!("{}|{bar}\n{}", row(&rows[0]), rows[1..].iter().map(row).collect::<String>());
        }
        st(&b["text"]).lines().map(|l| format!("- {}\n", l.trim_start_matches("· "))).collect()
    };
    FENCE.replace_all(s, one).into_owned()
}

// ---------------------------------------------------------------- 찾을 것
/// 사진이나 지도를 붙일 것을 답에 나온 차례대로. fill 이 같은 차례로 센다.
pub(super) fn entries(ans: &str) -> Vec<(Kind, Card)> {
    let mut out = vec![];
    for c in FENCE.captures_iter(ans) {
        match Kind::of(&c[1]) {
            Some(kind @ (Kind::Place | Kind::Thing | Kind::Plan)) => out.extend(cards(&c[3], kind == Kind::Plan).into_iter().map(|x| (kind, x))),
            Some(Kind::Versus) => {
                let rows = versus(&c[3]).unwrap_or_default();
                let seen = rows.first().is_some_and(|r| r[0] == "사진");
                let card = |name: &String| Card { name: name.clone(), find: if seen { name.clone() } else { String::new() }, ..Default::default() };
                out.extend(rows.first().into_iter().flat_map(|r| &r[1..]).map(|n| (Kind::Versus, card(n))));
            }
            _ => {}
        }
    }
    out
}

/// 블록에 적힌 이름과 찾을 이름 모두.
pub fn names(ans: &str) -> Vec<String> {
    entries(ans).into_iter().flat_map(|(_, c)| [c.name, c.find]).filter(|n| !n.is_empty()).collect()
}
