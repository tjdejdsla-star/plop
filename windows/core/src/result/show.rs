//! 결과 하나에서 사람에게 보일 것 고르기(server/readable.py 의 show_for, server/server.py 의 done 다듬기).
//! 결과 파일, 보고가 따로 보여 주자고 적은 파일, 앱을 고친 전후 화면, 설명 그림을 한 줄로 세운다.
use super::files::{self, Found};
use super::plain::{has, rx};
use super::shots::{self, Pair};
use super::{pics, thumbs, viewable};
use crate::util::*;
use serde_json::{json, Value};

const MAX: usize = 8;

// 결과물이 글 자체인 일. 이런 일은 글을 결과 자리에 보이고, 아니면 작업 기록으로만 둔다
rx!(WRITING, r"메모|글\b|글 |안내문|공문|편지|해설|설명서|조사|정리|요약|점검표|목록|계획|기획안|보고서|원고|대본|문구|목차|체크리스트|일정표|명단|레시피");

/// 화면에 실을 칸. 이름은 화면이 읽는 그대로다.
#[derive(Clone, Debug, Default)]
pub struct Shown {
    pub file: Option<Value>,
    /// 결과 파일의 종류(image, html, text …)
    pub kind: Option<&'static str>,
    pub thumb: Option<String>,
    /// 결과를 그림으로 설명한 것(전후 화면이 있으면 그것을 한 장에 붙인 것)
    pub explain: Option<String>,
    pub diagram: Option<String>,
    pub shots: Vec<Value>,
    pub show: Vec<Value>,
    /// 결과 자리에 보이지 않은 글(작업 기록)
    pub log: Option<String>,
}

/// 그 일이 낸 것. rep 은 jobs.report.
pub fn of(id: i64, title: &str, path: &str, rep: &Value, pairs: &[Pair]) -> Shown {
    let mut s = Shown::default();
    let main = files::look(path);
    if let Some(f) = &main {
        s.kind = Some(f.kind);
        s.file = Some(viewable::tag(json!({"url": format!("/jobs/{id}/file"), "kind": f.kind, "name": files::name(&f.path)})));
        s.thumb = thumbs::can(f).then(|| format!("/done/{id}/thumb"));
        s.diagram = explain(path).map(|_| format!("/done/{id}/explain"));
        s.explain = s.diagram.clone();
    }
    if !pairs.is_empty() {
        s.shots = shots::public(id, pairs);
        s.explain = Some(format!("/done/{id}/shots"));
        s.thumb = Some(format!("/done/{id}/thumb"));
    }
    line_up(&mut s, id, title, main.as_ref(), &picked(id, rep));
    s
}

/// 결과 옆에 "결과이름-설명.svg"(또는 png) 로 둔 설명 그림.
pub fn explain(path: &str) -> Option<Found> {
    let stem = path.rsplit_once('.').map(|x| x.0).filter(|s| !s.is_empty() && !s.ends_with("-설명"))?;
    ["svg", "png"].iter().find_map(|e| files::look(&format!("{stem}-설명.{e}"))).filter(|f| f.kind == "image")
}

/// 보고가 따로 보여 주자고 적은 파일(보여 줄 것:). n 은 그 목록에서의 자리다.
fn picked(id: i64, rep: &Value) -> Vec<(Found, Value)> {
    let list = rep["show_files"].as_array().into_iter().flatten().enumerate();
    list.filter_map(|(n, x)| {
        let f = files::look(st(&x["path"]))?;
        let item = item(&f, &format!("/done/{id}/show/{n}"), st(&x["caption"]));
        Some((f, item))
    })
    .collect()
}

/// 보여 줄 것 한 칸.
pub fn item(f: &Found, url: &str, caption: &str) -> Value {
    let name = files::name(&f.path);
    let mut v = match f.kind {
        "html" => viewable::tag(json!({"kind": "page", "url": url})),
        "text" => json!({"kind": "doc", "url": format!("{url}/doc")}),
        kind => viewable::tag(json!({"kind": kind, "url": url, "name": name})),
    };
    if !caption.is_empty() {
        v["caption"] = json!(caption);
    }
    pics::measure(&mut v, &f.path);
    v
}

fn line_up(s: &mut Shown, id: i64, title: &str, main: Option<&Found>, picked: &[(Found, Value)]) {
    s.show = picked.iter().map(|p| p.1.clone()).collect();
    let doc = format!("/done/{id}/doc");
    match main.filter(|m| !picked.iter().any(|p| p.0.path == m.path)) {
        // 결과물이 글 자체인 일이고 달리 보일 것이 없을 때만 글을 결과 자리에
        Some(f) if f.kind == "text" => {
            if picked.is_empty() && s.shots.is_empty() && has(&WRITING, title) {
                s.show.push(json!({"kind": "doc", "url": doc}));
            } else {
                s.log = Some(doc);
            }
        }
        Some(f) => s.show.insert(0, item(f, &format!("/jobs/{id}/file"), "")),
        None => {}
    }
    s.show.extend(s.shots.iter().map(|p| json!({"kind": "pair", "name": p["name"], "before": p["before"], "after": p["after"]})));
    if let Some(d) = &s.diagram {
        s.show.push(json!({"kind": "image", "url": d, "caption": "한눈에 보기"}));
    }
    s.show.truncate(MAX);
    pics::name(&mut s.show); // name 은 남겨 둔다: 결과 카드가 파일 목록과 맞춰 볼 때 쓴다
}

impl Shown {
    /// 있는 칸만 싣는다.
    pub fn put(&self, d: &mut Value) {
        let mut set = |k: &str, v: Value| {
            if truthy(&v) {
                d[k] = v;
            }
        };
        set("file", json!(self.file));
        set("thumb", json!(self.thumb));
        set("explain", json!(self.explain));
        // 설명 그림은 전후 화면이 그 자리를 차지했을 때만 따로 싣는다
        if !self.shots.is_empty() {
            set("diagram", json!(self.diagram));
        }
        set("shots", json!(self.shots));
        set("show", json!(self.show));
        set("log", json!(self.log));
    }
}

#[cfg(test)]
mod tests {
    use super::super::files::tests::room;
    use super::*;

    #[test]
    fn a_page_comes_first_and_its_note_becomes_the_log() {
        let work = room();
        let d = work.join("작업실/drafts");
        std::fs::write(d.join("화면.html"), "<h1>안녕</h1>").unwrap();
        std::fs::write(d.join("화면-설명.svg"), "<svg/>").unwrap();
        std::fs::write(d.join("글.md"), "# 글").unwrap();
        let s = of(3, "화면 만들기", "작업실/drafts/화면.html", &Value::Null, &[]);
        let page = viewable::tag(json!({"kind": "page", "url": "/jobs/3/file"}));
        assert_eq!(s.thumb.as_deref(), page["thumb"].as_str());
        assert_eq!(
            s.show,
            vec![page, json!({"kind": "image", "url": "/done/3/explain", "caption": "한눈에 보기", "save": "한눈에 보기.jpg", "title": "한눈에 보기"})]
        );
        assert_eq!((s.kind, s.explain.as_deref()), (Some("html"), Some("/done/3/explain")));
        // 글을 쓰는 일이면 글이 결과다
        assert_eq!(of(4, "안내문 쓰기", "작업실/drafts/글.md", &Value::Null, &[]).show, vec![json!({"kind": "doc", "url": "/done/4/doc"})]);
        let s = of(5, "단추 고치기", "작업실/drafts/글.md", &Value::Null, &[]);
        assert_eq!((s.show.len(), s.log.as_deref()), (0, Some("/done/5/doc")));
    }

    #[test]
    fn files_named_by_the_report_are_shown_with_their_captions() {
        let work = room();
        std::fs::write(work.join("작업실/a.pdf"), "%PDF-").unwrap();
        std::fs::write(work.join("작업실/b.md"), "글").unwrap();
        let rep = json!({"show_files": [{"path": "없는.png"}, {"path": "작업실/a.pdf", "caption": "표지"}, {"path": "작업실/b.md"}]});
        let s = of(6, "문서", "작업실/a.pdf", &rep, &[]);
        assert_eq!(
            s.show,
            vec![json!({"kind": "pdf", "url": "/done/6/show/1", "name": "a.pdf", "caption": "표지"}), json!({"kind": "doc", "url": "/done/6/show/2/doc"})]
        );
        let mut d = json!({});
        s.put(&mut d);
        assert_eq!(d["file"]["url"], "/jobs/6/file");
        assert!(d.get("shots").is_none() && d.get("log").is_none());
    }
}
