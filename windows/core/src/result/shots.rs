//! 고친 앱의 전후 화면(server/server.py 의 _shots). 일하는 AI 가 결과를 두는 폴더에 "플롭-번호-전-화면이름.jpg", "…-후-…" 로 찍어 둔다.
//! 움직임을 고친 일은 "플롭-번호-영상-화면이름.mp4" 도 둔다.
use super::files::{look, relative, stamp, Found};
use super::page::escape;
use super::plain::{grp, has, rx};
use crate::conf;
use crate::store::Store;
use crate::util::head;
use base64::Engine;
use parking_lot::Mutex;
use serde_json::{json, Value};
use std::collections::{BTreeMap, HashMap};
use std::path::PathBuf;
use std::sync::{Arc, LazyLock};
use std::time::SystemTime;

const MAX: usize = 4;
const FILMS: usize = 3;
/// 보고에 붙는 볼 것의 수
const SHOW_MAX: usize = 6;

rx!(NAME, r"(?i)^플롭-(\d+)-(전|후)(?:-(.+))?\.(?:jpe?g|png|webp)$");

rx!(FILM, r"(?i)^플롭-(\d+)-영상(?:-(.+))?\.(?:mp4|mov|m4v)$");

/// 화면 하나의 앞과 뒤. 새로 만든 화면이면 앞이 없다.
#[derive(Clone, Debug)]
pub struct Pair {
    pub name: String,
    pub before: Option<Found>,
    pub after: Found,
}

struct Shot {
    name: String,
    after: bool,
    path: PathBuf,
}

type Index = Arc<HashMap<i64, Vec<Shot>>>;

/// 폴더에 파일이 생기거나 없어져야 바뀌는 것이라, 그대로면 앞에 모은 것을 쓴다.
static SEEN: LazyLock<Mutex<Option<(PathBuf, SystemTime, Index)>>> = LazyLock::new(Mutex::default);

fn index() -> Index {
    let dir = conf::drafts_dir();
    let Ok(at) = std::fs::metadata(&dir).and_then(|m| m.modified()) else { return Index::default() };
    let mut seen = SEEN.lock();
    if let Some((d, t, i)) = seen.as_ref() {
        // 방금 바뀐 폴더는 같은 때 안에 또 바뀔 수 있어 다시 읽는다
        if *d == dir && *t == at && at.elapsed().is_ok_and(|e| e.as_secs() > 2) {
            return i.clone();
        }
    }
    let mut out: HashMap<i64, Vec<Shot>> = HashMap::new();
    for f in std::fs::read_dir(&dir).into_iter().flatten().flatten() {
        let file = f.file_name().to_string_lossy().into_owned();
        if let Ok(Some(c)) = NAME.captures(file.as_str()) {
            let shot = Shot { name: grp(&c, 3).into(), after: grp(&c, 2) == "후", path: f.path() };
            out.entry(grp(&c, 1).parse().unwrap_or(0)).or_default().push(shot);
        }
    }
    let out = Arc::new(out);
    *seen = Some((dir, at, out.clone()));
    out
}

/// (찍은 일, 화면 이름)마다 앞과 뒤
type Sets<'a> = BTreeMap<(i64, &'a str), (Option<Found>, Option<Found>)>;

/// 폴더에 남은 모든 판. 화면에 내보낼 때는 current로 이번 판만 고른다.
pub fn of(s: &Store, ids: &[i64]) -> HashMap<i64, Vec<Pair>> {
    let index = index();
    if index.is_empty() || ids.is_empty() {
        return HashMap::new();
    }
    let owner = owners(s, ids);
    let mut found: HashMap<i64, Sets> = HashMap::new();
    for (source, target) in &owner {
        for shot in index.get(source).into_iter().flatten() {
            let Some(f) = look(&relative(&shot.path)) else { continue };
            let pair = found.entry(*target).or_default().entry((*source, &shot.name)).or_default();
            *(if shot.after { &mut pair.1 } else { &mut pair.0 }) = Some(f);
        }
    }
    let pairs = |sets: Sets| -> Vec<Pair> {
        sets.into_iter().filter_map(|((_, name), (before, after))| Some(Pair { name: name.into(), before, after: after? })).collect()
    };
    found.into_iter().map(|(id, sets)| (id, pairs(sets))).filter(|(_, p)| !p.is_empty()).collect()
}

// Windows에서는 파일에 기록된 시각이 방금 읽은 시스템 시계보다 이를 수 있다.
// 두 시각이 가까울 때만, 이어 시키기 직전의 사진과 대조한다. 오래된 대화는 종전 기준을 쓴다.
const TICK: f64 = 2.0;

pub(super) fn version(path: &std::path::Path) -> Option<(f64, String)> {
    let meta = path.metadata().ok()?;
    let t = meta.modified().ok()?.duration_since(SystemTime::UNIX_EPOCH).ok()?;
    let key = format!("{}:{}:{}", super::files::name(path), t.as_nanos(), meta.len());
    Some((t.as_secs_f64(), crate::util::sha256_hex(key.as_bytes())[..24].to_owned()))
}

pub(crate) fn at_turn(s: &Store, job: i64, start: f64) -> Option<Value> {
    // 앞 차례가 글뿐이어도 다음 부탁에서 처음으로 시안을 만들 수 있다.
    // 빈 목록도 기록해야 시계가 조금 느린 파일을 기존 사진과 구분할 수 있다.
    let files = index();
    if files.is_empty() {
        return Some(json!([]));
    }
    let mut marks = Vec::new();
    for (source, _) in owners(s, &[job]) {
        for shot in files.get(&source).into_iter().flatten() {
            let (at, key) = version(&shot.path)?;
            if at >= start - TICK {
                if marks.len() >= 64 {
                    return None;
                }
                marks.push(key);
            }
        }
    }
    Some(json!(marks))
}

/// 시안이 있는 일은 이어 시킨 뒤 찍은 사진만 쓴다. 오래되어 이어 시킨 말이 없으면 지난 끝냄을 기준으로 삼는다.
fn trim_drafts(s: &Store, all: &mut HashMap<i64, Vec<Pair>>) {
    if all.is_empty() {
        return;
    }
    let list = all.keys().map(i64::to_string).collect::<Vec<_>>().join(",");
    let sql = format!(
        r#"SELECT j.id, j.path, k.v AS drafts, json_extract(r.v, '$."' || j.id || '"[#-1].shots') AS marks, coalesce(json_extract(r.v, '$."' || j.id || '"[#-1].at'),
                  (SELECT at FROM done WHERE job_id=j.id ORDER BY at DESC, id DESC LIMIT 1 OFFSET 1)) AS since
           FROM jobs j JOIN kv k ON k.k='drafts:' || j.id LEFT JOIN kv r ON r.k=? WHERE j.id IN ({list})"#
    );
    for r in s.q(&sql, [crate::state::ROUNDS]) {
        let id = r.i("id");
        if crate::drafts::drafts_only(r.json("drafts"), r.s("path")) {
            all.remove(&id);
        } else if let (Some(start), Some(pairs)) = (r.of("since"), all.get_mut(&id)) {
            let saved = r.json("marks");
            let fresh = |f: &Found| {
                if let Some(marks) = saved.as_array() {
                    version(&f.path).is_some_and(|(t, key)| t >= start - TICK && !marks.iter().any(|m| m == &key))
                } else {
                    time(f).and_then(|t| t.duration_since(SystemTime::UNIX_EPOCH).ok()).is_some_and(|t| t.as_secs_f64() >= start)
                }
            };
            pairs.retain_mut(|p| {
                p.before = p.before.take().filter(fresh);
                fresh(&p.after)
            });
        }
    }
}

fn time(f: &Found) -> Option<SystemTime> {
    f.path.metadata().and_then(|m| m.modified()).ok()
}

/// 목록과 사진 주소가 같은 순번을 쓰도록, 이전 차례의 사진을 뺀 다음에 정렬하고 수를 제한한다.
pub fn current(s: &Store, ids: &[i64]) -> HashMap<i64, Vec<Pair>> {
    let mut all = of(s, ids);
    trim_drafts(s, &mut all);
    all.retain(|_, pairs| {
        pairs.sort_by_key(|p| time(p.before.as_ref().unwrap_or(&p.after)));
        pairs.truncate(MAX);
        !pairs.is_empty()
    });
    all
}

/// 화면을 열 때와 지난 카드의 사본을 남길 때 같은 사진을 찾는다.
pub fn find(pairs: &[Pair], at: &str) -> Option<Found> {
    let (n, side) = at.split_at_checked(at.len().checked_sub(1)?)?;
    let pair = pairs.get(n.parse::<usize>().ok()?)?;
    match side {
        "a" => Some(pair.after.clone()),
        "b" => pair.before.clone(),
        _ => None,
    }
}

fn owners(s: &Store, ids: &[i64]) -> Vec<(i64, i64)> {
    let list = ids.iter().map(i64::to_string).collect::<Vec<_>>().join(",");
    let kids = s.q(&format!("SELECT id,parent FROM jobs WHERE parent IN ({list})"), []);
    ids.iter().map(|i| (*i, *i)).chain(kids.iter().map(|k| (k.i("id"), k.i("parent")))).collect()
}

/// 찍어 둔 움직임을 보고가 보여 줄 것의 맨 앞에 세운다.
pub fn add_films(s: &Store, id: i64, report: &mut Value) {
    let ids: Vec<i64> = owners(s, &[id]).into_iter().map(|(source, _)| source).collect();
    let film = |f: std::fs::DirEntry| {
        let file = f.file_name().to_string_lossy().into_owned();
        let c = FILM.captures(file.as_str()).ok()??;
        let path = ids.contains(&grp(&c, 1).parse().ok()?).then(|| relative(&f.path()))?;
        let found = look(&path)?;
        let scene = if grp(&c, 2).is_empty() { "움직임" } else { grp(&c, 2) };
        Some((stamp(&found.path), json!({"path": path, "caption": head(scene, 40)})))
    };
    let mut films: Vec<(u64, Value)> = std::fs::read_dir(conf::drafts_dir()).into_iter().flatten().flatten().filter_map(film).collect();
    if films.is_empty() {
        return;
    }
    films.sort_by_key(|f| f.0); // 찍은 차례
    let mut show: Vec<Value> = films.into_iter().take(FILMS).map(|f| f.1).collect();
    let had = report["show_files"].as_array().into_iter().flatten().filter(|x| !show.iter().any(|f| f["path"] == x["path"])).cloned();
    show.extend(had.collect::<Vec<_>>());
    show.truncate(SHOW_MAX);
    if !report.is_object() {
        *report = json!({});
    }
    report["show_files"] = json!(show);
}

/// 고친 움직임을 찍은 영상인가.
pub fn is_film(name: &str) -> bool {
    has(&FILM, name)
}

/// 화면에 보낼 모양. 다시 찍으면 주소가 달라져 옛 그림이 남지 않는다.
pub fn public(job: i64, pairs: &[Pair]) -> Vec<Value> {
    let url = |n: usize, f: &Found, side: &str| format!("/done/{job}/shot/{n}{side}?v={}", stamp(&f.path));
    pairs
        .iter()
        .enumerate()
        .map(|(n, p)| {
            let wide = |f: &Found| super::pics::wide(&f.path);
            json!({
                "name": p.name, "before": p.before.as_ref().map(|b| url(n, b, "b")), "after": url(n, &p.after, "a"),
                "ratios": {"before": p.before.as_ref().map(wide), "after": wide(&p.after)},
            })
        })
        .collect()
}

/// 전후를 한 장에 붙인 그림. 세로 화면은 나란히, 가로 화면은 위아래로.
pub fn sheet(pairs: &[Pair]) -> Option<String> {
    let (mut parts, mut y) = (String::new(), 28);
    for p in pairs {
        if !p.name.is_empty() {
            parts += &format!(r##"<text x="30" y="{}" font-size="26" font-weight="700" fill="#16181c">{}</text>"##, y + 22, escape(&p.name));
            y += 44;
        }
        let sides: Vec<(&Found, &str)> = match &p.before {
            Some(b) => vec![(b, "전"), (&p.after, "후")],
            None => vec![(&p.after, "새로 생긴 화면")],
        };
        let sized: Vec<(&Found, &str, (u32, u32))> =
            sides.into_iter().map(|(f, label)| Some((f, label, image::image_dimensions(&f.path).ok()?))).collect::<Option<_>>()?;
        if sized.iter().all(|s| s.2 .1 > s.2 .0) {
            let mut tallest = 0;
            for (n, s) in sized.iter().enumerate() {
                tallest = tallest.max(put(&mut parts, s, 30 + n as u32 * 380, y, 360)?);
            }
            y += tallest + 36;
        } else {
            for s in &sized {
                y += put(&mut parts, s, 30, y, 740)? + 24;
            }
            y += 12;
        }
    }
    Some(format!(
        r##"<svg xmlns="http://www.w3.org/2000/svg" width="800" height="{y}" viewBox="0 0 800 {y}" font-family="Malgun Gothic, Apple SD Gothic Neo, sans-serif"><rect width="800" height="{y}" fill="#ffffff"/>{parts}</svg>"##
    ))
}

/// 이름표와 그림 하나. 차지한 높이를 돌려준다.
fn put(parts: &mut String, (f, label, (w, h)): &(&Found, &str, (u32, u32)), x: u32, y: u32, width: u32) -> Option<u32> {
    let height = (width as f64 * *h as f64 / (*w).max(1) as f64).round() as u32;
    let data = base64::engine::general_purpose::STANDARD.encode(std::fs::read(&f.path).ok()?);
    *parts += &format!(r##"<text x="{x}" y="{}" font-size="22" font-weight="600" fill="#6b6f76">{label}</text>"##, y + 20);
    *parts += &format!(r#"<image x="{x}" y="{}" width="{width}" height="{height}" href="data:{};base64,{data}"/>"#, y + 34, f.ctype);
    *parts += &format!(r##"<rect x="{x}" y="{}" width="{width}" height="{height}" fill="none" stroke="#d9dbdf"/>"##, y + 34);
    Some(34 + height)
}

#[cfg(test)]
mod tests {
    use super::super::files::tests::room;
    use super::*;

    #[test]
    fn before_and_after_are_paired() {
        let work = room();
        let app = work.app();
        let id = app.store.ins("INSERT INTO jobs(title,status) VALUES('화면 고치기','done')", []);
        let kid = app.store.ins("INSERT INTO jobs(title,status,parent) VALUES('미션','done',?)", [id]);
        let save = |name: String, w: u32, h: u32| image::RgbImage::new(w, h).save(work.join("작업실/drafts").join(name)).unwrap();
        save(format!("플롭-{id}-전-설정.png"), 40, 80);
        save(format!("플롭-{id}-후-설정.png"), 40, 80);
        save(format!("플롭-{kid}-후-새 화면.png"), 80, 40);
        save(format!("플롭-{id}-전-짝없음.png"), 40, 80);
        let got = &current(&app.store, &[id])[&id];
        assert_eq!(got.len(), 2);
        let seen = public(id, got);
        assert!(seen.iter().any(|s| s["name"] == "새 화면" && s["before"].is_null()));
        assert!(seen.iter().any(|s| s["name"] == "설정" && s["before"].as_str().unwrap().contains("b?v=")));
        let svg = sheet(got).unwrap();
        assert!(svg.contains("새로 생긴 화면") && svg.contains("data:image/png;base64,"));
    }

    #[test]
    fn near_a_round_boundary_only_the_new_picture_returns_even_with_the_same_mtime() {
        let work = room();
        let app = work.app();
        let s = &app.store;
        let id = s.ins("INSERT INTO jobs(title,status) VALUES('시안','done')", []);
        s.set(&format!("drafts:{id}"), json!({"round":2}));
        let tick = SystemTime::now() - std::time::Duration::from_millis(50);
        let save = |side: &str, w| {
            let path = work.join(format!("작업실/drafts/플롭-{id}-{side}-글씨.png"));
            image::RgbImage::new(w, 60).save(&path).unwrap();
            std::fs::File::options().write(true).open(path).unwrap().set_modified(tick).unwrap();
        };
        save("전", 40);
        save("후", 40);
        crate::threads::rounds::add_round(s, id, "더 크게", true);
        assert!(current(s, &[id]).is_empty());
        save("후", 360);
        let pairs = current(s, &[id]);
        assert_eq!(pairs[&id].len(), 1);
        assert!(pairs[&id][0].before.is_none());
        assert_eq!(image::image_dimensions(&pairs[&id][0].after.path).unwrap(), (360, 60));
    }

    #[test]
    fn first_drafts_keep_only_new_photos_even_when_file_times_match() {
        let work = room();
        let app = work.app();
        let s = &app.store;
        let id = s.ins("INSERT INTO jobs(title,status) VALUES('글','done')", []);
        let tick = SystemTime::now() - std::time::Duration::from_millis(50);
        let save = |side: &str| {
            let path = work.join(format!("작업실/drafts/플롭-{id}-{side}-게시판.png"));
            image::RgbImage::new(80, 40).save(&path).unwrap();
            std::fs::File::options().write(true).open(path).unwrap().set_modified(tick).unwrap();
        };
        save("전");
        crate::threads::rounds::add_round(s, id, "이번엔 시안도 보여 줘", true);
        s.set(&format!("drafts:{id}"), json!({"round":1}));
        save("후");
        let pairs = current(s, &[id]);
        assert_eq!(pairs[&id].len(), 1);
        assert!(pairs[&id][0].before.is_none());
        assert_eq!(pairs[&id][0].name, "게시판");
    }

    #[test]
    fn old_screens_do_not_take_the_new_rounds_places() {
        let work = room();
        let app = work.app();
        let s = &app.store;
        let id = s.ins("INSERT INTO jobs(title,status) VALUES('시안','done')", []);
        s.set(&format!("drafts:{id}"), json!({"round":2}));
        let save = |name: &str| {
            let file = work.join(format!("작업실/drafts/플롭-{id}-후-{name}.png"));
            image::RgbImage::new(80, 40).save(&file).unwrap();
            file
        };
        let start = crate::util::now() - 5.0;
        s.set(crate::state::ROUNDS, json!({id.to_string():[{"at":start}]}));
        for n in 0..MAX {
            let old = std::fs::File::options().write(true).open(save(&n.to_string())).unwrap();
            old.set_modified(SystemTime::UNIX_EPOCH + std::time::Duration::from_secs_f64(start - 60.0)).unwrap();
        }
        let new = save("새 사진");
        let got = &current(s, &[id])[&id];
        assert_eq!(got.len(), 1);
        assert_eq!(find(got, "0a").unwrap().path.canonicalize().unwrap(), new.canonicalize().unwrap());
        assert!(find(got, "0b").is_none() && find(got, "1a").is_none());
    }

    #[test]
    fn a_film_of_the_change_leads_what_is_shown() {
        let work = room();
        let app = work.app();
        let id = app.store.ins("INSERT INTO jobs(title,status) VALUES('움직임 고치기','done')", []);
        let kid = app.store.ins("INSERT INTO jobs(title,status,parent) VALUES('미션','done',?)", [id]);
        let mut rep = Value::Null;
        add_films(&app.store, id, &mut rep);
        assert!(rep.is_null());
        for name in [format!("플롭-{id}-영상-열기.mp4"), format!("플롭-{kid}-영상.mov"), "플롭-99999-영상-남의 것.mp4".into()] {
            std::fs::write(work.join("작업실/drafts").join(name), "film").unwrap();
        }
        let film = format!("작업실/drafts/플롭-{id}-영상-열기.mp4");
        rep = json!({"text": "고쳤어요.", "show_files": [{"path": "작업실/drafts/글.md", "caption": "글"}, {"path": film, "caption": "AI 가 적은 말"}]});
        add_films(&app.store, id, &mut rep);
        let show: Vec<&str> = rep["show_files"].as_array().unwrap().iter().map(|x| x["caption"].as_str().unwrap()).collect();
        assert_eq!(show.len(), 3);
        assert!(show[..2].contains(&"열기") && show[..2].contains(&"움직임") && show[2] == "글");
        assert_eq!(rep["text"], "고쳤어요.");
    }
}
