//! 하루 정리 한 장(server/daily.py page). 스크립트는 없고, 들어가는 값은 모두 글자로만 보이게 바꿔 넣는다.
use super::digest::{Digest, Left};
use crate::prelude::*;
use crate::result::page::{escape, sheet};
use crate::schedule::when::say;

const CSS: &str = include_str!("page.css");
const FONT: &str = "https://cdn.jsdelivr.net/gh/orioncactus/pretendard/dist/web/variable/pretendardvariable-dynamic-subset.min.css";
/// 바깥에서 받는 것은 글꼴뿐이고, 어디로도 보내지 못한다
pub const CSP: &str = "default-src 'none'; style-src 'unsafe-inline' https://cdn.jsdelivr.net; font-src data: https://cdn.jsdelivr.net; \
     img-src data:; base-uri 'none'; form-action 'none'; frame-ancestors 'self'";

fn section(title: &str, body: &str) -> String {
    format!(r#"<section class="card"><h2>{title}</h2>{body}</section>"#)
}

fn number(label: &str, n: i64, waiting: bool) -> String {
    let focus = if waiting && n > 0 { " waiting" } else { "" };
    format!(r#"<div class="num sq{focus}"><span class="k">{label}</span><b{}>{n}</b></div>"#, if n == 0 { r#" class="zero""# } else { "" })
}

fn wide(name: &str, text: &str) -> String {
    format!(r#"<div class="row wide"><span class="t">{name}</span><span>{}</span></div>"#, escape(text))
}

fn bar(l: &Left, now: f64) -> String {
    let Some(p) = l.pct else {
        return format!(r#"<div class="bar"><div class="top"><span>{}</span><span>아직 모름</span></div><i></i></div>"#, l.name);
    };
    let reset = l.reset.map(|t| format!(" · {}에 풀림", say::time(t, now))).unwrap_or_default();
    format!(r#"<div class="bar"><div class="top"><b>{p}%</b><span>{}{}</span></div><i><u style="width:{p}%"></u></i></div>"#, l.name, escape(&reset))
}

fn done(d: &Digest) -> String {
    let one = |x: &super::digest::Done| {
        let sum = if x.summary.is_empty() { String::new() } else { format!(r#"<span class="s">{}</span>"#, escape(&x.summary)) };
        format!(r#"<div class="row"><span class="t">{}</span><span>{}</span>{sum}</div>"#, x.at, escape(&x.title))
    };
    if d.done.is_empty() {
        return r#"<p class="none">오늘 끝난 일은 없어요.</p>"#.into();
    }
    d.done.iter().map(one).collect()
}

fn waiting(d: &Digest) -> String {
    let w = &d.wait;
    let mut out: String = w.lists().iter().flat_map(|(name, list)| list.iter().map(|t| wide(name, t))).collect();
    if w.agents > 0 {
        out += &wide("에이전트", &format!("답을 기다리는 질문 {}개", w.agents));
    }
    if w.open > 0 {
        out += &wide("진행 중", &format!("진행 중이거나 대기 중인 일 {}개", w.open));
    }
    out
}

pub fn page(d: &Digest) -> String {
    let now = now();
    let mut out = format!(
        r#"<!doctype html><html lang="ko"><head><meta charset="utf-8"><meta name="viewport" content="width=device-width,initial-scale=1,viewport-fit=cover"><title>하루 정리 {}</title><link rel="stylesheet" href="{FONT}"><style>{}{CSS}</style></head><body><main><span class="k">하루 정리</span><h1>{}</h1><div class="nums">{}{}{}</div>"#,
        d.day(),
        sheet(),
        d.title,
        number("끝난 일", d.done.len() as i64, false),
        number("기다리는 것", d.wait.count(), true),
        number("내일까지 예약", d.ahead.len() as i64, false)
    );
    out += &section("끝난 일", &done(d));
    if !d.news.is_empty() {
        out += &section("소식", &format!(r#"<p class="note">{}</p>"#, escape(&d.news_line(12))));
    }
    if d.wait.count() > 0 || d.wait.open > 0 {
        out += &section("기다리는 것", &waiting(d));
    }
    let mut left: String = d.left.iter().map(|l| bar(l, now)).collect();
    if !d.shares.is_empty() {
        left += &format!(r#"<p class="note">오늘 AI별 작업 횟수: {}</p>"#, escape(&d.share_line()));
    }
    out += &section("남은 한도", &left);
    if !d.ahead.is_empty() {
        let row = |a: &super::digest::Ahead| {
            let tell = if a.remind { "알림 · " } else { "" };
            format!(
                r#"<div class="row wide" style="grid-template-columns:1fr"><span>{tell}{}</span><span class="s" style="grid-column:1">{}</span></div>"#,
                escape(&a.text),
                escape(&a.when)
            )
        };
        out += &section("내일까지 예약", &d.ahead.iter().map(row).collect::<String>());
    }
    out + &format!("<footer>plop 이 {}에 모은 정리</footer></main></body></html>", d.made)
}
