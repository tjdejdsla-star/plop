//! 결과를 보여 주는 주소(server/server.py 의 r_job_file·r_thumb·r_explain·r_shot, server/readable.py 의 doc·show, outgate.py 의 보고 수준).
//!   /jobs/N/file            결과 파일(?download=1 이면 내려받기)      /done/N/thumb    작은 미리 보기
//!   /done/N/log             작업 기록과 AI 가 끝맺으며 쓴 글 한 장
//!   /done/N/doc             글 결과를 덩이로(?html=1 이면 한 장)      /done/N/explain  설명 그림
//!   /done/N/show/M …        보고가 따로 보여 주자고 적은 M 번째 것    /done/N/shots    전후 화면
//!   /jobs/N/diff            일이 git 폴더에서 바꾼 파일              /jobs/N/diff/img 고친 그림의 앞과 뒤
use super::files::{self, Found};
use super::words::{Level, LEVELS};
use super::{blocks, changes, hwp, lines, page, shots, show, thumbs, viewable};
use crate::app::A;
use crate::http::*;
use crate::store::Row;
use crate::util::*;
use crate::{conf, i18n};
use serde_json::{json, Value};
use std::cell::RefCell;

const DOC_BYTES: u64 = 400 * 1024;
const DOC_CSP: &str = "sandbox allow-scripts; default-src 'none'; style-src 'unsafe-inline'; script-src 'unsafe-inline'; img-src 'self' data:";
const KEEP: &str = "private, max-age=3600";

pub fn routes(r: &mut Router) {
    r.get("/jobs/{n}/file", file);
    r.get("/jobs/{n}/diff", |app, rq| {
        let j = job(app, rq)?;
        let mut v = changes::of(app, &j);
        crate::expert::told(app, j.i("id"), &mut v);
        Ok(v.into())
    });
    r.get("/jobs/{n}/diff/img", changed_picture);
    r.get("/done", |app, rq| Ok(crate::state::older(app, rq.q("before").and_then(|n| n.parse().ok()).unwrap_or(0)).into()));
    r.get("/done/{n}/thumb", thumb);
    r.get("/done/{n}/round/{n}/image/{n}", |app, rq| match super::history::get(&app.store, rq.n(0), rq.n(1), rq.n(2) as usize, rq.q("side")) {
        Some(f) => files::send(&viewable::of(rq, f), rq.q_on("download")),
        None => bad(404, "원본 사진이 없어요."),
    });
    r.get("/jobs/{n}/thumb", thumb); // 앞 판의 앱이 쓰는 이름
    r.get("/done/{n}/explain", explain);
    r.get("/done/{n}/log", log);
    r.get("/done/{n}/shots", sheet);
    r.get("/done/{n}/shot/{s}", shot);
    r.get("/done/{n}/preview.pdf", |app, rq| {
        let f = preview_file(app, rq)?;
        files::send(&f, rq.q_on("download"))
    });
    r.get("/done/{n}/preview.pdf/thumb", |app, rq| {
        let f = preview_file(app, rq)?;
        small(&format!("preview-{}-{}", rq.n(0), rq.q("v").unwrap_or_default()), Some(&f), rq)
    });
    r.get("/done/{n}/doc", |app, rq| Src::main(app, rq)?.doc(rq));
    r.get("/done/{n}/doc/img/{n}", |app, rq| Src::main(app, rq)?.doc_image(rq, 1));
    r.get("/done/{n}/show/{n}", |app, rq| Src::extra(app, rq)?.open(rq));
    r.get("/done/{n}/show/{n}/thumb", |app, rq| Src::extra(app, rq)?.thumb(rq));
    r.get("/done/{n}/show/{n}/doc", |app, rq| Src::extra(app, rq)?.doc(rq));
    r.get("/done/{n}/show/{n}/img/{n}", |app, rq| Src::extra(app, rq)?.doc_image(rq, 2));
    r.get("/report/level", |_, _| Ok(level().into()));
    r.post("/report/level", set_level);
}

fn job(app: &A, rq: &Rq) -> Result<Row, Bad> {
    app.store.job(rq.n(0)).ok_or_else(|| Bad::new(404, "그 일을 찾지 못했어요."))
}

fn preview_file(app: &A, rq: &Rq) -> Result<Found, Bad> {
    super::preview::open(&app.store, &job(app, rq)?, rq.q("v").unwrap_or_default())
        .ok_or_else(|| Bad::new(404, "중간본이 바뀌었어요. 대화에서 최신 파일을 열어 주세요."))
}

fn file(app: &A, rq: &Rq) -> Res {
    match files::seen(job(app, rq)?.s("path")) {
        Some(f) => hwp::asked(rq, &f.path).unwrap_or_else(|| files::send(&viewable::of(rq, f), rq.q_on("download"))),
        None => bad(404, "보여 줄 수 있는 결과 파일이 없어요."),
    }
}

fn changed_picture(app: &A, rq: &Rq) -> Res {
    let side = rq.q("side").unwrap_or("after");
    if !["before", "after"].contains(&side) {
        return bad(400, "side 는 before 나 after 예요.");
    }
    match changes::picture(&job(app, rq)?, rq.q("path").unwrap_or(""), side == "before") {
        Ok(f) => files::send(&f, false),
        Err(why) => bad(404, why),
    }
}

// ---------------------------------------------------------------- 그림
/// 그림을 잠깐 간직하게 하고 내준다. 다시 만들면 주소(?v=)나 파일 이름이 달라진다.
fn picture(f: &Found) -> Res {
    let mut r = files::send(f, false)?;
    if let Reply::File(x) = &mut r {
        x.headers.retain(|h| h.0 != "cache-control");
        x.headers.push(("cache-control", KEEP.into()));
    }
    Ok(r)
}

fn small(key: &str, f: Option<&Found>, rq: &Rq) -> Res {
    if rq.q_on("strip") {
        if let Some(path) = f.and_then(|src| thumbs::strip(key, src)) {
            return picture(&Found { path, kind: "image", ctype: "image/png" });
        }
        // 목록에서만 쓰는 작은 그림이다. SVG·AVIF를 줄일 수 없는 기기에서는
        // 원래 그림을 그대로 보여 준다. 문서나 사라진 파일로 대체하지 않는다.
        if let Some(img) = f.filter(|x| x.kind == "image" && matches!(x.ctype, "image/svg+xml" | "image/avif")) {
            return picture(img);
        }
    }
    if rq.q_on("focus") {
        if let Some(path) = f.and_then(|src| thumbs::result_screen(key, src)) {
            return picture(&Found { path, kind: "image", ctype: "image/png" });
        }
    }
    match f.and_then(|f| thumbs::of(key, f)) {
        Some(path) => picture(&Found { path, kind: "image", ctype: "image/jpeg" }),
        None => bad(404, "미리 보기 그림을 만들 수 없어요."),
    }
}

/// 앱을 고친 일은 고친 뒤 화면이 작은 그림이다.
fn thumb(app: &A, rq: &Rq) -> Res {
    let j = job(app, rq)?;
    let id = j.i("id");
    let shot = shots::current(&app.store, &[id]).remove(&id).map(|p| p[0].after.clone());
    small(&id.to_string(), shot.or_else(|| files::seen(j.s("path"))).as_ref(), rq)
}

fn explain(app: &A, rq: &Rq) -> Res {
    match show::explain(job(app, rq)?.s("path")) {
        Some(f) => files::send(&viewable::of(rq, f), false),
        None => bad(404, "설명 그림이 없어요."),
    }
}

/// AI 가 끝맺으며 쓴 글을 한 장으로. 결과 파일이 없는 일도 무엇을 했는지 읽을 수 있다.
/// 작업 기록: 적힌 차례마다 때와 한 줄, 그 아래 AI 가 남긴 말, 결과로 적어 둔 작업 기록 파일.
pub(super) fn record(j: &Row) -> Vec<Value> {
    let (notes, rep) = (j.json("notes"), j.json("report"));
    let line = |n: &Value| json!({"t": "li", "text": format!("{} {}", hm(num(&n["at"])), i18n::t(crate::threads::text::display_note(st(&n["t"]))))});
    let mut rows: Vec<Value> = notes.as_array().into_iter().flatten().filter(|n| truthy(&n["t"])).map(line).collect();
    if let Some(text) = [st(&rep["said"]), j.s("result_text")].into_iter().find(|t| !t.trim().is_empty()) {
        rows.push(json!({"t": "h", "level": 2, "text": i18n::t("AI가 남긴 말")}));
        rows.extend(blocks::blocks(&lines::unmarked(text), false, None));
    }
    if let Some(f) = files::look(j.s("path")).filter(|_| files::is_log(j.s("path"))) {
        rows.extend(blocks::blocks(&files::text_of(&f.path, DOC_BYTES), false, None));
    }
    rows
}

fn log(app: &A, rq: &Rq) -> Res {
    let j = job(app, rq)?;
    let rows = record(&j);
    if rows.is_empty() {
        return bad(404, "남은 기록이 없어요.");
    }
    let body = page::page(j.s("title"), &rows);
    Ok(Reply::Bytes(Blob { ctype: "text/html; charset=utf-8".into(), body: body.into(), headers: files::guarded(DOC_CSP) }))
}

fn shot(app: &A, rq: &Rq) -> Res {
    let id = rq.n(0);
    let pairs = shots::current(&app.store, &[id]).remove(&id).unwrap_or_default();
    match shots::find(&pairs, rq.s(1)) {
        Some(f) if rq.q_on("strip") => {
            if let Some(path) = thumbs::strip(&format!("{id}-shot"), &f) {
                return picture(&Found { path, kind: "image", ctype: "image/png" });
            }
            picture(&f)
        }
        Some(f) => picture(&f),
        None => bad(404, "그 화면 사진이 없어요."),
    }
}

fn sheet(app: &A, rq: &Rq) -> Res {
    let id = rq.n(0);
    let Some(pairs) = shots::current(&app.store, &[id]).remove(&id) else { return bad(404, "전후 화면 사진이 없어요.") };
    match shots::sheet(&pairs) {
        Some(svg) => Ok(Reply::Bytes(Blob { ctype: "image/svg+xml".into(), body: svg.into(), headers: files::guarded(files::PICTURE_CSP) })),
        None => bad(404, "전후 화면 사진을 열지 못했어요."),
    }
}

// ---------------------------------------------------------------- 글과 따로 보여 줄 것
/// 보여 줄 파일 하나: 결과 파일(main)이거나, 보고의 보여 줄 것 가운데 하나(extra).
struct Src {
    key: String,
    title: String,
    /// 적힌 자리(글 안의 그림은 여기서부터 찾는다)
    place: String,
    /// 글 안 그림의 주소 앞부분
    images: String,
    found: Found,
}

impl Src {
    fn main(app: &A, rq: &Rq) -> Result<Src, Bad> {
        let j = Src::job(app, rq)?;
        let id = j.i("id");
        Src::at(id.to_string(), j.s("title"), j.s("path"), format!("/done/{id}/doc/img/"))
    }

    fn extra(app: &A, rq: &Rq) -> Result<Src, Bad> {
        let j = Src::job(app, rq)?;
        let (id, n) = (j.i("id"), rq.n(1));
        let rep = j.json("report");
        let Some(f) = rep["show_files"].get(n as usize) else { return bad(404, "보여 줄 것이 없어요.") };
        let title = [st(&f["caption"]), j.s("title")].into_iter().find(|t| !t.is_empty()).unwrap_or("");
        Src::at(format!("{id}-s{n}"), title, st(&f["path"]), format!("/done/{id}/show/{n}/img/"))
    }

    fn job(app: &A, rq: &Rq) -> Result<Row, Bad> {
        app.store.job(rq.n(0)).ok_or_else(|| Bad::new(404, "그 일이 없어요."))
    }

    fn at(key: String, title: &str, place: &str, images: String) -> Result<Src, Bad> {
        match files::seen(place) {
            Some(found) => Ok(Src { key, title: title.into(), place: files::relative(&found.path), images, found }),
            None => bad(404, "보여 줄 수 있는 결과가 없어요."),
        }
    }

    fn thumb(&self, rq: &Rq) -> Res {
        small(&self.key, Some(&self.found), rq)
    }

    /// 글(md·txt)을 화면으로 열면 날 글 대신 다듬은 한 장을 준다. 표 자료(csv·json)는 그대로.
    fn open(&self, rq: &Rq) -> Res {
        let written = self.found.kind == "text" && page::is_written(&files::name(&self.found.path));
        if written && !rq.q_on("raw") && !rq.q_on("download") {
            return self.html();
        }
        hwp::asked(rq, &self.found.path).unwrap_or_else(|| files::send(&viewable::of(rq, self.found.clone()), rq.q_on("download")))
    }

    fn doc(&self, rq: &Rq) -> Res {
        if self.found.kind != "text" {
            return bad(404, "글로 된 결과가 아니에요.");
        }
        if rq.q_on("html") {
            return self.html();
        }
        Ok(json!({"title": self.title, "blocks": self.read().0}).into())
    }

    fn html(&self) -> Res {
        let html = page::page(&self.title, &self.read().0);
        Ok(Reply::Bytes(Blob { ctype: "text/html; charset=utf-8".into(), body: html.into(), headers: files::guarded(DOC_CSP) }))
    }

    /// 글의 덩이와, 글 안에서 나온 차례대로의 그림.
    fn read(&self) -> (Vec<Value>, Vec<Found>) {
        let text = files::text_of(&self.found.path, DOC_BYTES);
        // 코드에 적힌 #, *, 그림 경로는 문서 서식이 아니다. 들여쓴 일반 글도 공백을 살려 보낸다.
        let suffix = ext(&self.found.path);
        if matches!(suffix.as_str(), "py" | "js" | "ts" | "css" | "sh" | "ps1" | "bat" | "sql" | "yml" | "yaml" | "toml" | "xml")
            || (suffix == "txt" && text.lines().any(|line| line.starts_with([' ', '\t'])))
        {
            return (vec![json!({"t": "code", "lang": suffix, "text": text})], vec![]);
        }
        let dir = self.place.rsplit_once('/').map(|x| x.0).unwrap_or("");
        let images = RefCell::new(vec![]);
        let url = |place: &str| {
            let place = files::unwrap(place);
            // 글 옆에 둔 그림이 먼저, 없으면 작업 폴더에서 센 자리
            let f = files::look(format!("{dir}/{place}").trim_start_matches('/')).or_else(|| files::look(&place))?;
            (f.kind == "image").then(|| {
                images.borrow_mut().push(f);
                format!("{}{}", self.images, images.borrow().len() - 1)
            })
        };
        let list = blocks::blocks(&text, false, Some(&url));
        (list, images.into_inner())
    }

    fn doc_image(&self, rq: &Rq, at: usize) -> Res {
        match self.read().1.get(rq.n(at) as usize) {
            Some(f) => files::send(&viewable::of(rq, f.clone()), false),
            None => bad(404, "그림이 없어요."),
        }
    }
}

// ---------------------------------------------------------------- 보고 수준
fn level() -> Value {
    let all: Vec<Value> = LEVELS.iter().map(|(_, id, label, desc)| json!({"id": id, "label": label, "desc": desc})).collect();
    json!({"report_level": Level::now().id(), "report_levels": all})
}

fn set_level(app: &A, rq: &Rq) -> Res {
    let d = rq.json()?;
    let id = if d["report_level"].is_null() { st(&d["level"]) } else { st(&d["report_level"]) };
    if Level::of(id).is_none() {
        let ids: Vec<&str> = LEVELS.iter().map(|l| l.1).collect();
        return bad(400, format!("report_level 은 {} 가운데 하나예요.", ids.join(", ")));
    }
    conf::save(json!({"report_level": id})).map_err(|e| Bad::new(500, e))?;
    app.store.changed();
    let mut out = level();
    out["ok"] = json!(true);
    Ok(out.into())
}

#[cfg(test)]
mod literal_tests {
    use super::*;

    #[test]
    fn strips_work_for_vectors_without_a_system_thumbnailer() {
        use crate::store::NewJob;
        let work = files::tests::room();
        let app = work.app();
        let id = app.store.add_job(NewJob { title: "간판 도안".into(), raw: "간판 도안".into(), status: "done".into(), ..Default::default() });
        let place = "작업실/drafts/도안.svg";
        let original = work.join(place);
        std::fs::write(&original, r#"<svg xmlns="http://www.w3.org/2000/svg" width="300" height="200"><rect width="300" height="200" fill="blue"/></svg>"#).unwrap();
        let rep = json!({"show_files":[{"path":place}]}).to_string();
        app.store.x("UPDATE jobs SET path=?, report=? WHERE id=?", rusqlite::params![place, rep, id]);
        for route in [format!("/done/{id}/thumb"), format!("/done/{id}/show/0/thumb"), format!("/jobs/{id}/thumb")] {
            let url = format!("{route}?strip=1");
            let rq = Rq::new("GET", &url, Default::default(), Default::default(), crate::http::Peer::Phone("test".into()));
            let Reply::File(f) = crate::http::handle(&app, rq) else { panic!("그림이 없는 주소 {url}") };
            assert!(f.headers.iter().any(|(k, v)| *k == "content-security-policy" && v == files::PICTURE_CSP));
            if !crate::os::media::HERE {
                assert_eq!(f.ctype, "image/svg+xml");
                // A Windows temp directory can have both an 8.3 alias and its long name.
                assert_eq!(f.path.canonicalize().unwrap(), original.canonicalize().unwrap());
            }
            assert!(f.ctype.starts_with("image/"));
        }
    }

    #[test]
    fn narrow_list_previews_use_the_same_file_without_replacing_the_original() {
        use crate::store::NewJob;
        let work = files::tests::room();
        let app = work.app();
        let id = app.store.add_job(NewJob { title: "책장터".into(), raw: "책장터".into(), status: "done".into(), ..Default::default() });
        let place = "작업실/drafts/작은그림.html";
        let original = work.join(place);
        std::fs::write(&original, "<main>책장터</main>").unwrap();
        image::RgbImage::from_pixel(390, 844, image::Rgb([20, 30, 40])).save(original.with_extension("html.preview.png")).unwrap();
        image::RgbImage::from_pixel(336, 202, image::Rgb([203, 88, 13])).save(original.with_extension("html.focus.png")).unwrap();
        let rep = json!({"show_files":[{"path":place}]}).to_string();
        app.store.x("UPDATE jobs SET path=?, report=? WHERE id=?", rusqlite::params![place, rep, id]);
        let file =
            |url: &str| match crate::http::handle(&app, Rq::new("GET", url, Default::default(), Default::default(), crate::http::Peer::Phone("test".into()))) {
                Reply::File(f) => f.path,
                _ => panic!("그림이 없는 주소 {url}"),
            };
        for route in [format!("/done/{id}/thumb"), format!("/done/{id}/show/0/thumb"), format!("/jobs/{id}/thumb")] {
            let path = file(&format!("{route}?v=5&strip=1"));
            let img = image::open(&path).unwrap().to_rgb8();
            assert_eq!(img.dimensions(), (198, 132));
            assert_eq!(img.get_pixel(90, 65)[0], 203);
            assert_ne!(file(&route), path);
            let opened = file(&format!("{route}?v=5&focus=1"));
            assert_eq!(image::image_dimensions(opened).unwrap(), (336, 202));
            assert_ne!(image::image_dimensions(file(&route)).unwrap(), (198, 132));
        }
        assert_eq!(std::fs::read_to_string(file(&format!("/jobs/{id}/file"))).unwrap(), "<main>책장터</main>");
    }

    #[test]
    fn preserve_code_and_indentation_without_reading_image_references() {
        let work = files::tests::room();
        for (extension, text) in [("py", "# 작은 제목\nif True:\n    print('<b>')\n# ![예](예.png)"), ("txt", "첫 줄\n    둘째 줄\n\t셋째 줄")] {
            let place = format!("작업실/drafts/결과.{extension}");
            std::fs::write(work.join(&place), text).unwrap();
            let src = Src::at("1".into(), "글", &place, "/done/1/doc/img/".into()).ok().unwrap();
            let (blocks, images) = src.read();
            assert_eq!(blocks, vec![json!({"t":"code","lang":extension,"text":text})]);
            assert!(images.is_empty());
            let page = page::page("글", &blocks);
            assert!(page.contains("<pre") && page.contains(&page::escape(text)));
        }
    }
}
