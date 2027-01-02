//! 결과 하나에서 사람에게 보일 것 고르기(server/readable.py 의 show_for, server/server.py 의 done 다듬기).
//! 결과 파일, 보고가 따로 보여 주자고 적은 파일, 앱을 고친 전후 화면, 설명 그림을 한 줄로 세운다.
use super::files::{self, Found};
use super::plain::{has, rx};
use super::shots::{self, Pair};
use super::{pics, thumbs, viewable};
use crate::store::{Row, Store};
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
    let main = files::seen(path);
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
    line_up(&mut s, id, title, main.as_ref(), &picked(id, rep), pairs);
    s
}

/// 일 하나가 보여 줄 것. 결과 화면과 스레드의 카드가 같다.
pub fn list(s: &Store, j: &Row, rep: &Value) -> Vec<Value> {
    let id = j.i("id");
    let pairs = shots::current(s, &[id]).remove(&id).unwrap_or_default();
    let mut all = of(id, j.s("title"), j.s("path"), rep, &pairs).show;
    if !pairs.is_empty() {
        all.retain(|x| x["url"] != format!("/done/{id}/explain")); // 전후 화면이 설명 그림을 대신한다
    }
    all
}

fn proof(p: &Value) -> Value {
    json!({"kind": "pair", "name": p["name"], "before": p["before"], "after": p["after"], "ratios": p["ratios"]})
}

/// 올리기를 여쭐 때 볼 것: 앱을 고친 전후 화면과 움직임.
pub fn screens(s: &Store, j: &Row) -> Vec<Value> {
    let film = |v: &Value| v["kind"] == "video" && shots::is_film(st(&v["name"]));
    let id = j.i("id");
    let pairs = shots::current(s, &[id]).remove(&id).unwrap_or_default();
    let shown = of(id, j.s("title"), j.s("path"), &j.json("report"), &pairs);
    // 설치 확인에서는 원본 대신 확인 사진을 계속 쓴다.
    shown.show.into_iter().filter(film).chain(shown.shots.iter().map(proof)).take(MAX).collect()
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
        let f = files::seen(st(&x["path"]))?;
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
        "text" => json!({"kind": "doc", "url": format!("{url}/doc"), "name": name}),
        kind => viewable::tag(json!({"kind": kind, "url": url, "name": name})),
    };
    super::interaction::mark(f, &mut v);
    if !caption.is_empty() {
        v["caption"] = json!(caption);
    }
    super::hwp::mark(&mut v, &f.path);
    pics::measure(&mut v, &f.path);
    v
}

fn line_up(s: &mut Shown, id: i64, title: &str, main: Option<&Found>, picked: &[(Found, Value)], pairs: &[Pair]) {
    // 대표 주소와 추가 주소가 같은 파일을 가리킬 때만 한 번 보여 준다.
    s.show = picked
        .iter()
        .map(|(found, item)| {
            let mut item = item.clone();
            if main.is_some_and(|f| f.path == found.path) {
                item["main"] = json!(true);
            }
            item
        })
        .collect();
    let doc = format!("/done/{id}/doc");
    let front = main.filter(|m| !picked.iter().any(|p| p.0.path == m.path));
    match front {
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
    // 작은 확인용 사진은 원본과 같은 화면일 때만 생략한다. 원래 주소와 전후 묶음은 바꾸지 않는다.
    // 대표 글은 따로 기록하며 사진 앞에 한 칸을 차지하지 않는다.
    let sources = front.filter(|m| m.kind != "text").into_iter().chain(picked.iter().map(|p| &p.0));
    let photos: Vec<_> = sources.take(MAX).enumerate().filter(|(_, f)| f.kind == "image").collect();
    for (pair, shot) in pairs.iter().zip(&s.shots) {
        if pair.before.is_none() {
            let twin = photos.iter().find(|(n, f)| {
                let Some(item) = s.show.get(*n).filter(|it| it["kind"] == "image") else { return false };
                let (Some(a), Some(b)) = (item["ratio"].as_f64(), shot["ratios"]["after"].as_f64()) else { return false };
                (a - b).abs() <= 0.001 + a * 0.002 && super::duplicates::same(&f.path, &pair.after.path)
            });
            if let Some(&(n, _)) = twin {
                let mut aliases = s.show[n]["same_proof"].take().as_array().cloned().unwrap_or_default();
                aliases.push(shot["after"].clone());
                s.show[n]["same_proof"] = Value::Array(aliases);
                continue;
            }
        }
        s.show.push(proof(shot));
    }
    if let Some(d) = &s.diagram {
        s.show.push(json!({"kind": "image", "url": d, "caption": "한눈에 보기"}));
    }
    s.show.truncate(MAX);
    page_cover(&mut s.show);
    pics::name(&mut s.show); // name 은 남겨 둔다: 결과 카드가 파일 목록과 맞춰 볼 때 쓴다
}

/// 스크립트가 그리는 페이지의 축소판은 비어 있을 수 있다. 작업자가 붙인 실제 화면이
/// 있으면 가로세로비가 미리보기 칸에 가장 가까운 것을 사용한다. 링크와 사진은 그대로 둔다.
fn page_cover(items: &mut [Value]) {
    let [page, shots @ ..] = items else { return };
    if page["kind"] != "page" || page["interaction"] != "try" || !shots.iter().all(|p| p["kind"] == "pair" && !truthy(&p["before"]) && truthy(&p["after"])) {
        return;
    }
    let distance = |p: &&Value| (p["ratios"]["after"].as_f64().unwrap_or_default() - 1.65).abs();
    if let Some(cover) = shots.iter().min_by(|a, b| distance(a).total_cmp(&distance(b))) {
        page["thumb"] = cover["after"].clone();
        if let Some(name) = page["caption"].as_str().and_then(|s| s.strip_suffix(" 눌러 보기")).filter(|s| !s.is_empty()) {
            page["caption"] = json!(name);
        }
    }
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
    use crate::conf;

    #[test]
    fn a_live_page_keeps_its_link_and_uses_a_real_capture_when_possible() {
        let page = json!({"kind":"page","url":"/done/1/show/0","thumb":"/t","interaction":"try","caption":"예시 눌러 보기"});
        let mut list =
            vec![page.clone(), json!({"kind":"pair","after":"/phone","ratios":{"after":0.5}}), json!({"kind":"pair","after":"/desk","ratios":{"after":1.6}})];
        page_cover(&mut list);
        assert_eq!(list[0]["thumb"], "/desk");
        assert_eq!(list[0]["url"], "/done/1/show/0");
        assert_eq!(list[0]["caption"], "예시");
        assert_eq!(list[1]["after"], "/phone");
        list[0] = page;
        list[1]["before"] = json!("/earlier");
        page_cover(&mut list);
        assert_eq!(list[0]["thumb"], "/t");
    }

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
            vec![
                json!({"kind": "pdf", "url": "/done/6/show/1", "name": "a.pdf", "caption": "표지", "main": true}),
                json!({"kind": "doc", "url": "/done/6/show/2/doc", "name":"b.md"})
            ]
        );
        let mut d = json!({});
        s.put(&mut d);
        assert_eq!(d["file"]["url"], "/jobs/6/file");
        assert!(d.get("shots").is_none() && d.get("log").is_none());
    }

    #[test]
    fn a_picture_kept_with_the_users_own_papers_is_shown_but_writing_there_is_not() {
        let work = room();
        let papers = conf::home().join("Documents");
        std::fs::create_dir_all(&papers).unwrap();
        for (name, body) in [("표.pdf", "%PDF-"), ("일기.md", "글"), ("token.pdf", "%PDF-")] {
            std::fs::write(papers.join(name), body).unwrap();
        }
        let rep = json!({"show_files": [{"path": papers.join("표.pdf")}, {"path": papers.join("일기.md")}, {"path": papers.join("token.pdf")}]});
        assert_eq!(of(7, "문서", "", &rep, &[]).show, vec![json!({"kind": "pdf", "url": "/done/7/show/0", "name": "표.pdf"})]);
        assert!(files::look(&papers.join("표.pdf").to_string_lossy()).is_none() && work.is_dir());
    }

    #[test]
    fn a_fixed_screen_is_shown_before_and_after() {
        let work = room();
        let app = work.app();
        let id = app.store.ins("INSERT INTO jobs(title,status,path) VALUES('단추 고치기','done','작업실/drafts/기록.md')", []);
        let save = |name: String| image::RgbImage::new(40, 80).save(work.join("작업실/drafts").join(name)).unwrap();
        std::fs::write(work.join("작업실/drafts/기록.md"), "# 기록").unwrap();
        save(format!("플롭-{id}-전-설정.png"));
        save(format!("플롭-{id}-후-설정.png"));
        std::fs::write(work.join(format!("작업실/drafts/플롭-{id}-영상-열기.mp4")), "film").unwrap();
        let mut rep = json!({});
        shots::add_films(&app.store, id, &mut rep);
        app.store.update_job_quiet(id, json!({"report": rep}));
        let kinds: Vec<Value> = screens(&app.store, &app.store.job(id).unwrap()).iter().map(|s| s["kind"].clone()).collect();
        assert_eq!(kinds, ["video", "pair"]);
        std::fs::write(work.join("작업실/drafts/기록-설명.svg"), "<svg/>").unwrap();
        let shown = |rep: &Value| list(&app.store, &app.store.job(id).unwrap(), rep).iter().map(|s| s["kind"].clone()).collect::<Vec<_>>();
        assert_eq!(shown(&Value::Null), ["pair"], "전후 화면이 설명 그림을 대신한다");
    }
}
