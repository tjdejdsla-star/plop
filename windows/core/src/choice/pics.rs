//! 보기를 보여 주는 그림이나 화면(server/choice.py 의 _pic_of·look_of). 시안을 고르는 카드도 같은 꼴을 쓴다.
use crate::http::{bad, Res, Rq};
use crate::prelude::*;
use crate::result::files::{self, Found};
use crate::result::{pics, thumbs, viewable};

/// 화면(html)의 첫 모습을 찍는 비율
pub const PAGE: f64 = 1.6;
const PLACE_MAX: usize = 400;

/// 보기에 적힌 파일. 보여 줄 수 있는 것만.
fn file(place: &str) -> Option<Found> {
    files::look(place).filter(|f| ["image", "html", "pdf"].contains(&f.kind))
}

/// AI 가 적은 자리 가운데 카드에 남길 것.
pub fn keep(place: &Value) -> Option<&str> {
    Some(st(place).trim()).filter(|p| p.chars().count() <= PLACE_MAX && file(p).is_some())
}

/// 그림 한 칸. 바로 그리지 못하는 화면과 문서에는 첫 모습(thumb)을 붙인다.
pub fn one(f: &Found, url: &str, name: &str) -> Value {
    let kind = match f.kind {
        "image" | "pdf" => f.kind,
        _ => "page",
    };
    let mut pic = json!({"kind": kind, "url": url, "name": name});
    crate::result::interaction::mark(f, &mut pic);
    if kind != "image" {
        pic["ratio"] = json!(PAGE);
        if thumbs::can(f) {
            pic["thumb"] = json!(format!("{url}/thumb"));
        }
    }
    pics::measure(&mut pic, &f.path);
    pic
}

pub fn of(ask: i64, n: usize, option: &Value) -> Option<Value> {
    Some(one(&file(st(&option["pic"]))?, &format!("/ask/{ask}/pic/{n}"), st(&option["label"])))
}

/// 보기를 놓는 모양: side 나란히, rows 줄마다, stage 크게 하나씩. 보기마다 그림이 있을 때만 정한다.
/// 자세히 봐야 하는 넓은 화면은 크게, 설명이 길거나 많으면 줄마다.
pub fn look(options: &[Value]) -> Option<&'static str> {
    let n = options.len();
    if n < 2 || options.iter().any(|o| o["pic"].is_null()) {
        return None;
    }
    let ratio = |o: &&Value| o["pic"]["ratio"].as_f64().unwrap_or(1.0) > 1.25;
    let wide = options.iter().filter(ratio).count() * 2 > n;
    let said: usize = options.iter().map(|o| st(&o["sub"]).chars().count()).sum();
    Some(match () {
        _ if wide && (n > 2 || options.iter().any(|o| o["pic"]["kind"] == "page")) => "stage",
        _ if said > 60 * n || n > 4 => "rows",
        _ => "side",
    })
}

fn found(app: &A, rq: &Rq) -> Option<Found> {
    let more = app.store.ask(rq.n(0)).filter(super::is_choice)?.json("more");
    file(st(&more["options"].get(rq.n(1) as usize)?["pic"]))
}

pub fn file_of(app: &A, rq: &Rq) -> Res {
    match found(app, rq) {
        Some(f) => files::send(&viewable::of(rq, f), false),
        None => bad(404, "그 그림을 찾지 못했어요."),
    }
}

pub fn thumb(app: &A, rq: &Rq) -> Res {
    match found(app, rq).and_then(|f| thumbs::of(&format!("ask{}-{}", rq.n(0), rq.n(1)), &f)) {
        Some(path) => files::send(&Found { path, kind: "image", ctype: "image/jpeg" }, false),
        None => bad(404, "미리 보기 그림을 만들지 못했어요."),
    }
}
