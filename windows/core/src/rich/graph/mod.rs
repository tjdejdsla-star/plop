//! 도표(server/graph.py): ```차트 블록을 내용에 맞는 모양으로.
//!   value  칸의 글을 수와 때로      text  수를 글로      data  블록 읽기
//!   scale  자리와 눈금              rows  가로로 눕는 모양, 막대, 쌓기      time  기간      plot  선, 분포, 흩어짐, 격자
//!
//! 값을 읽고 모양을 고르고 자리(0~1)와 글자까지 여기서 정한다. 화면은 받은 자리에 놓기만 하므로 이상한 값이 와도 그림이 틀어지지 않는다.
//! 종류를 적지 않았거나 그 값으로 그릴 수 없는 종류면 값에 맞는 것으로 바꾸고, 끝내 그릴 수 없으면 표만 보인다.
//! 덩이의 칸은 server/API.md 의 "답의 모양"에 있다.
use data::Data;
use serde_json::{json, Value};

macro_rules! rx {
    ($($(#[$doc:meta])* $name:ident = $pat:expr;)*) => { $(static $name: LazyLock<Regex> = LazyLock::new(|| Regex::new($pat).expect("고정 정규식"));)* };
}

mod data;
mod plot;
mod rows;
mod scale;
mod text;
mod time;
mod value;

/// 읽는 줄
const ROWS: usize = 2000;
/// 표에 싣는 줄
const TABLE: usize = 200;
/// 가로 막대에서 먼저 보이는 줄
const FOLD: usize = 10;
/// 선 하나에 그리는 점
const POINTS: usize = 240;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Form {
    Line,
    Bar,
    Share,
    Stack,
    Goal,
    Change,
    Range,
    Time,
    Funnel,
    Flow,
    Hist,
    Dots,
    Grid,
    Multi,
}

const WORDS: [(Form, &str, &str); 14] = [
    (Form::Line, "line", "선 꺾은선 추이 영역 line area trend"),
    (Form::Bar, "bar", "막대 가로막대 세로막대 순위 묶음 bar column rank grouped"),
    (Form::Share, "share", "비율 비중 원그래프 파이 도넛 구성 pie donut doughnut share"),
    (Form::Stack, "stack", "쌓기 쌓은막대 누적 누적막대 stack stacked"),
    (Form::Goal, "goal", "달성 진행 진척 목표 게이지 progress goal gauge meter"),
    (Form::Change, "change", "전후 덤벨 before-after dumbbell change"),
    (Form::Range, "range", "범위 구간 range"),
    (Form::Time, "time", "기간 간트 타임라인 gantt timeline schedule"),
    (Form::Funnel, "funnel", "단계 깔때기 퍼널 전환 funnel"),
    (Form::Flow, "flow", "증감 폭포 워터폴 waterfall"),
    (Form::Hist, "hist", "분포 히스토그램 도수 histogram distribution"),
    (Form::Dots, "dots", "흩어짐 산점도 분산 상관 scatter bubble"),
    (Form::Grid, "grid", "격자 히트맵 열지도 heatmap grid"),
    (Form::Multi, "multi", "나란히 multiples"),
];

impl Form {
    fn of(word: &str) -> Option<Form> {
        let word = word.trim().to_lowercase().replace(' ', "");
        WORDS.iter().find(|(.., all)| all.split(' ').any(|w| w == word)).map(|w| w.0)
    }

    fn name(self) -> &'static str {
        WORDS.iter().find(|w| w.0 == self).map_or("", |w| w.1)
    }
}

/// 블록의 속을 (도표, 표의 줄들)로.
pub fn make(body: &str, want: &str) -> (Option<Value>, Vec<Vec<String>>) {
    let d = Data::read(body, want);
    let mut table = d.table();
    let Some(form) = choose(&d) else { return (None, table) };
    let mut g = json!({"form": form.name(), "title": d.title});
    let mut put = |more: Value| more.as_object().into_iter().flatten().for_each(|(k, v)| g[k] = v.clone());
    let shape = draw(form, &d);
    if !d.unit.is_empty() && form != Form::Time && matches!(shape["kind"].as_str(), Some("rows" | "columns")) {
        put(json!({"unit": d.unit}));
    }
    put(shape);
    if table.len() > TABLE + 1 {
        table.truncate(TABLE + 1);
        put(json!({"note": d.say("표에는 앞의 200줄만 있어요", "The table shows the first 200 rows")}));
    }
    if form == Form::Hist {
        let row = |s: &Value| s.as_str().and_then(|s| s.rsplit_once(' ')).map(|(a, b)| vec![a.to_string(), b.to_string()]);
        table = vec![vec![d.say("구간", "Range").into(), d.say("개수", "Count").into()]];
        table.extend(g["say"].as_array().into_iter().flatten().filter_map(row));
    }
    g["alt"] = json!(alt(&g));
    (Some(g), table)
}

fn draw(form: Form, d: &Data) -> Value {
    match form {
        Form::Line => plot::line(d),
        Form::Bar => rows::bar(d),
        Form::Share => rows::share(d),
        Form::Stack => rows::stack(d),
        Form::Goal => rows::goal(d),
        Form::Change => rows::change(d),
        Form::Range => rows::range(d),
        Form::Time => time::time(d),
        Form::Funnel => rows::funnel(d),
        Form::Flow => rows::flow(d),
        Form::Hist => plot::hist(d),
        Form::Dots => plot::dots(d),
        Form::Grid => plot::grid(d),
        Form::Multi => plot::multi(d),
    }
}

/// 적힌 종류로 그릴 수 있으면 그것, 아니면 값에 가장 맞는 것.
fn choose(d: &Data) -> Option<Form> {
    use Form::*;
    let (n, one, timely) = (d.labels.len(), d.wide == 1, d.timely());
    let (plus, sum) = (d.flat.iter().all(|v| *v >= 0.0), d.flat.iter().sum::<f64>());
    if d.want == Some(Time) && time::spans(d).1.iter().any(Option::is_some) || d.want.is_none() && d.wide == 2 && time::all_spans(d) {
        return Some(Time);
    }
    let want = d.want.filter(|w| *w != Time);
    if (want == Some(Hist) || want.is_none() && d.wide == 0) && d.values().len() >= 5 {
        return Some(Hist);
    }
    let want = want.filter(|w| *w != Hist);
    if d.flat.is_empty() || n < 2 && !matches!(want, Some(Goal | Range | Change)) {
        return None;
    }
    let pairs = d.cells.iter().filter(|r| r.len() > 1 && r[0].is_some() && r[1].is_some()).count();
    let fits = match want {
        Some(Goal) => !one || d.unit == "%" || d.raw.iter().all(|r| rows::is_part(&r[0])),
        Some(Change | Range) => pairs > 0,
        Some(Dots) => pairs >= 3,
        Some(Grid) => !one,
        Some(Share) => one && plus && sum > 0.0,
        Some(Stack) => !one && plus && sum > 0.0,
        Some(Funnel) => one && plus && sum > 0.0,
        Some(Flow) => one,
        Some(Multi) => !one && n > 2,
        _ => false,
    };
    if fits {
        return want;
    }
    let free = want.is_none();
    if one {
        let long = want == Some(Line) && n > 2 || free && timely && n > 4 || want == Some(Bar) && timely && n > 31;
        let whole = free && plus && n <= 6 && d.unit == "%" && (99.0..=101.0).contains(&sum);
        return Some(if long {
            Line
        } else if whole {
            Share
        } else {
            Bar
        });
    }
    if (want == Some(Line) || free && timely) && n > 2 {
        return Some(if d.wide > 4 || plot::apart(d) { Multi } else { Line });
    }
    Some(if d.wide > 4 { Grid } else { Bar })
}

/// 그림을 볼 수 없을 때 읽을 한 줄.
fn alt(g: &Value) -> String {
    let list = |k: &str| g[k].as_array().cloned().unwrap_or_default();
    let of = |v: &Value, k: &str| v[k].as_str().unwrap_or_default().to_string();
    let bits: Vec<String> = match g["kind"].as_str() {
        Some("multi") => list("charts").iter().map(alt).collect(),
        Some("share") => list("parts").iter().map(|p| format!("{} {}", of(p, "name"), of(p, "text"))).collect(),
        Some("rows") => {
            let lanes = |r: &Value| r["lanes"].as_array().into_iter().flatten().map(|x| of(x, "text")).collect::<Vec<_>>().join(", ");
            list("rows").iter().map(|r| format!("{} {}", of(r, "name"), lanes(r))).collect()
        }
        _ => list("say").iter().flat_map(|x| x.as_array().cloned().unwrap_or_else(|| vec![x.clone()])).filter_map(|x| x.as_str().map(str::to_string)).collect(),
    };
    let (title, mut s) = (of(g, "title"), bits.join("; "));
    if s.chars().count() > 600 {
        let cut = crate::util::head(&s, 600);
        s = format!("{} …", cut.rsplit_once(';').map_or(cut.as_str(), |(a, _)| a));
    }
    if title.is_empty() {
        s
    } else {
        format!("{title}: {s}")
    }
}

#[cfg(test)]
mod tests;
