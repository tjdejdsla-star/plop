use super::*;
use crate::store::memory_store;
use known::{Finds, Spot};
use std::fs;
use std::path::Path;

/// 시험마다 따로 쓰는 홈.
fn home() -> Ground {
    let home = crate::result::files::real(&crate::temp::folder("home")).unwrap();
    Ground {
        docs: home.join("Documents"),
        desktop: home.join("Desktop"),
        downloads: home.join("Downloads"),
        drives: vec![],
        work: home.join("plop"),
        shop: home.join("plop/_AI작업실"),
        home,
    }
}

/// 표시 파일 하나를 넣은 폴더를 만든다.
fn make(g: &Ground, place: &str, mark: &str) -> PathBuf {
    let p = g.home.join(place);
    fs::create_dir_all(&p).unwrap();
    if !mark.is_empty() {
        fs::write(p.join(mark), "x").unwrap();
    }
    p
}

fn auto(g: &Ground, s: &Store, text: &str, spot: &Spot) -> Pick {
    let looks = look::Looks::default();
    Look { s, g, looks: &looks, again: true }.auto(text, spot)
}

fn at(p: &Pick) -> Option<&Path> {
    match &p.place {
        Place::Sure(f, _) => Some(&f.path),
        _ => None,
    }
}

#[test]
fn a_named_project_is_found() {
    let (h, s) = (home(), memory_store());
    let p = make(&h, "Projects/dotori", "package.json");
    make(&h, "Projects/recipes", "Cargo.toml");
    let got = auto(&h, &s, "dotori 로그인 화면 고쳐 줘", &Spot::default());
    assert_eq!(at(&got), Some(p.as_path()));
    assert!(matches!(&got.place, Place::Sure(f, "name") if f.kind == "웹·Node.js"));
    assert!(matches!(auto(&h, &s, "안녕, dotori", &Spot::default()).place, Place::Nowhere));
}

#[test]
fn a_folder_macos_would_ask_about_is_left_alone_while_sending() {
    let (h, s) = (home(), memory_store());
    let p = make(&h, "Documents/GitHub/dotori", "package.json");
    let find = || auto(&h, &s, "dotori 로그인 화면 고쳐 줘", &Spot::default());
    assert_eq!(at(&find()), Some(p.as_path()));
    fs::write(h.docs.join(crate::os::ASKS), "").unwrap();
    assert_eq!(at(&find()), None);
    let looks = look::Looks::default();
    assert!(Look { s: &s, g: &h, looks: &looks, again: true }.browse("로그인", &Spot::default()).denied, "고르는 화면에는 못 본 곳이 있다고 알린다");
    // 그 자리를 적어 주었으면 열어 보지 않고도 받는다
    assert_eq!(h.describe(&p, "직접 지정").map(|f| f.kind), Some("폴더".into()));
}

#[test]
fn two_folders_of_one_name_are_left_to_the_ai() {
    let (h, s) = (home(), memory_store());
    make(&h, "Projects/dotori", "package.json");
    make(&h, "GitHub/dotori", "Cargo.toml");
    let got = auto(&h, &s, "dotori 고쳐 줘", &Spot::default());
    assert!(matches!(&got.place, Place::Maybe(rows, names) if rows.len() == 2 && names == &["dotori"]));
}

#[test]
fn a_project_keeps_the_folder_it_has_used() {
    let (h, s) = (home(), memory_store());
    let p = make(&h, "Projects/garden", "index.html");
    let j = s.ins("INSERT INTO jobs(title,raw,status,topic,created) VALUES('표지','표지','done','유리 정원',?)", [now()]);
    s.set(&format!("folder:job:{j}"), json!({"path": p.to_string_lossy()}));
    let spot = Spot { project: "유리 정원".into(), thread: None };
    let got = auto(&h, &s, "첫 화면 글자 크기 키우게 수정해 줘", &spot);
    assert!(matches!(&got.place, Place::Sure(f, "room") if f.path == p));
}

#[test]
fn a_written_path_wins_even_with_a_particle() {
    let (h, s) = (home(), memory_store());
    let p = make(&h, "Projects/app one", "");
    let got = auto(&h, &s, "\"~/Projects/app one\" 에서 봐 줘", &Spot::default());
    assert_eq!(at(&got), Some(p.as_path()));
    let q = make(&h, "Projects/two", "");
    assert_eq!(at(&auto(&h, &s, "~/Projects/two에서 봐 줘", &Spot::default())), Some(q.as_path()));
}

#[cfg(target_os = "macos")]
#[test]
fn a_full_mac_path_is_read_when_quoted() {
    let (h, s) = (home(), memory_store());
    let p = make(&h, "Projects/three", "");
    assert_eq!(at(&auto(&h, &s, &format!("\"{}\" 에서 봐 줘", p.display()), &Spot::default())), Some(p.as_path()));
    assert!(matches!(auto(&h, &s, "/three 명령을 만들어 줘", &Spot::default()).place, Place::Nowhere));
}

#[test]
fn a_remembered_folder_that_moved_is_told_to_the_ai() {
    let (h, s) = (home(), memory_store());
    let p = make(&h, "Projects/moved", "package.json");
    let f = h.describe(&p, "직접 선택").unwrap();
    known::keep(&s, "가계부", Some(&h.row(&f)));
    assert_eq!(at(&auto(&h, &s, "가계부 앱 고쳐 줘", &Spot::default())), Some(p.as_path()));
    fs::remove_dir_all(&p).unwrap();
    assert!(matches!(auto(&h, &s, "가계부 앱 고쳐 줘", &Spot::default()).place, Place::Lost(_)));
}

#[test]
fn private_and_shared_places_are_refused() {
    let h = home();
    let g = &h;
    for p in [".ssh", "Projects/x/node_modules/y", "AppData/Local/z", "Projects/secrets"] {
        assert!(!g.safe(&make(g, p, ""), false), "{p}");
    }
    assert!(!g.safe(&make(g, "Documents", ""), false));
    assert!(g.safe(&make(g, "Documents", ""), true));
    assert!(g.safe(&make(g, "Documents/가계부", ""), false));
    assert!(!g.safe(&g.home, false) && !g.safe(Path::new("/etc"), false));
    assert_eq!(g.real("~/Documents/../.ssh"), None);
}

#[test]
fn a_changed_folder_is_not_the_chosen_one() {
    let h = home();
    let p = make(&h, "Projects/a", "");
    let row = h.row(&h.describe(&p, "직접 선택").unwrap());
    assert!(h.same(&row).is_some());
    let mut other = row.clone();
    other["stamp"] = json!("1-1");
    assert_eq!(h.same(&other), None);
    assert!(valid(&h, &json!({"none": true})).is_ok());
    assert_eq!(valid(&h, &other).unwrap_err().code, 409);
}

#[test]
fn nested_folders_of_one_name_are_one_place() {
    let h = home();
    make(&h, "Projects/toon", "");
    make(&h, "Projects/toon/toon", "Package.swift");
    let mut f = Finds::new(&h);
    for p in ["Projects/toon", "Projects/toon/toon"] {
        f.add(&h.home.join(p).to_string_lossy(), "이름 일치", 1, |_| true);
    }
    let got = f.places();
    assert_eq!(got.iter().map(|f| f.path.clone()).collect::<Vec<_>>(), [h.home.join("Projects/toon/toon")]);
}

#[test]
fn the_picker_shows_near_names() {
    let (h, s) = (home(), memory_store());
    let p = make(&h, "Projects/dotori-web", "package.json");
    let looks = look::Looks::default();
    let look = Look { s: &s, g: &h, looks: &looks, again: true };
    let got = look.browse("dotori", &Spot::default());
    assert_eq!((got.rows[0].path.clone(), got.rows[0].via), (p, "비슷한 이름"));
    assert!(look.browse("~/없는 곳", &Spot::default()).denied);
}

#[test]
fn the_base_folder_moves_only_to_a_fit_place() {
    let h = home();
    let p = make(&h, "Documents/플롭", "");
    assert_eq!(fit(&h, "~/Documents/플롭").unwrap(), p);
    assert_eq!(fit(&h, "~/Documents").unwrap(), h.docs);
    make(&h, ".ssh", "");
    let top = if cfg!(windows) { "C:/" } else { "/" };
    for (text, code) in [("~/없는 곳", 404), ("Documents", 404), ("", 404), ("~/.ssh", 403), ("~", 403), (top, 403)] {
        assert_eq!(fit(&h, text).unwrap_err().code, code, "{text}");
    }
}

#[test]
fn the_base_folder_in_the_settings_is_shown() {
    let d = crate::temp::data("workfolders");
    let to = d.join("바탕");
    conf::save(json!({"work_dir": to.to_string_lossy()})).unwrap();
    let app = crate::testing::Plop::new();
    let shown = json!({"work_dir": to.to_string_lossy(), "short": short(&to)});
    assert_eq!(app.call("GET", "/settings/workdir", Value::Null), Ok(shown.clone()));
    assert_eq!(app.call("POST", "/settings/workdir", json!({"path": to.join("없음").to_string_lossy()})), Err(404));
    assert_eq!(app.call("GET", "/settings/workdir", Value::Null), Ok(shown));
}
