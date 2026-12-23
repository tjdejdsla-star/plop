use super::*;
use crate::store::memory_store;
use known::{Finds, Spot};
use std::fs;
use std::path::Path;

/// 시험마다 따로 쓰는 홈. 끝나면 지운다.
struct Home(Ground);

impl Drop for Home {
    fn drop(&mut self) {
        let _ = fs::remove_dir_all(&self.0.home);
    }
}

fn home() -> Home {
    let at = std::env::temp_dir().join(format!("plop-home-{}", token(8)));
    fs::create_dir_all(&at).unwrap();
    let home = crate::result::files::real(&at).unwrap();
    let g = Ground {
        docs: home.join("Documents"),
        desktop: home.join("Desktop"),
        downloads: home.join("Downloads"),
        drives: vec![],
        work: home.join("plop"),
        shop: home.join("plop/_AI작업실"),
        home,
    };
    Home(g)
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
    let p = make(&h.0, "Projects/dotori", "package.json");
    make(&h.0, "Projects/recipes", "Cargo.toml");
    let got = auto(&h.0, &s, "dotori 로그인 화면 고쳐 줘", &Spot::default());
    assert_eq!(at(&got), Some(p.as_path()));
    assert!(matches!(&got.place, Place::Sure(f, "name") if f.kind == "웹·Node.js"));
    assert!(matches!(auto(&h.0, &s, "안녕, dotori", &Spot::default()).place, Place::Nowhere));
}

#[test]
fn two_folders_of_one_name_are_left_to_the_ai() {
    let (h, s) = (home(), memory_store());
    make(&h.0, "Projects/dotori", "package.json");
    make(&h.0, "GitHub/dotori", "Cargo.toml");
    let got = auto(&h.0, &s, "dotori 고쳐 줘", &Spot::default());
    assert!(matches!(&got.place, Place::Maybe(rows, names) if rows.len() == 2 && names == &["dotori"]));
}

#[test]
fn a_project_keeps_the_folder_it_has_used() {
    let (h, s) = (home(), memory_store());
    let p = make(&h.0, "Projects/garden", "index.html");
    let j = s.ins("INSERT INTO jobs(title,raw,status,topic,created) VALUES('표지','표지','done','유리 정원',?)", [now()]);
    s.set(&format!("folder:job:{j}"), json!({"path": p.to_string_lossy()}));
    let spot = Spot { project: "유리 정원".into(), thread: None };
    let got = auto(&h.0, &s, "첫 화면 글자 크기 키우게 수정해 줘", &spot);
    assert!(matches!(&got.place, Place::Sure(f, "room") if f.path == p));
}

#[test]
fn a_written_path_wins_even_with_a_particle() {
    let (h, s) = (home(), memory_store());
    let p = make(&h.0, "Projects/app one", "");
    let got = auto(&h.0, &s, "\"~/Projects/app one\" 에서 봐 줘", &Spot::default());
    assert_eq!(at(&got), Some(p.as_path()));
    let q = make(&h.0, "Projects/two", "");
    assert_eq!(at(&auto(&h.0, &s, "~/Projects/two에서 봐 줘", &Spot::default())), Some(q.as_path()));
}

#[test]
fn a_remembered_folder_that_moved_is_told_to_the_ai() {
    let (h, s) = (home(), memory_store());
    let p = make(&h.0, "Projects/moved", "package.json");
    let f = h.0.describe(&p, "직접 선택").unwrap();
    known::keep(&s, "가계부", Some(&h.0.row(&f)));
    assert_eq!(at(&auto(&h.0, &s, "가계부 앱 고쳐 줘", &Spot::default())), Some(p.as_path()));
    fs::remove_dir_all(&p).unwrap();
    assert!(matches!(auto(&h.0, &s, "가계부 앱 고쳐 줘", &Spot::default()).place, Place::Lost(_)));
}

#[test]
fn private_and_shared_places_are_refused() {
    let h = home();
    let g = &h.0;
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
    let p = make(&h.0, "Projects/a", "");
    let row = h.0.row(&h.0.describe(&p, "직접 선택").unwrap());
    assert!(h.0.same(&row).is_some());
    let mut other = row.clone();
    other["stamp"] = json!("1-1");
    assert_eq!(h.0.same(&other), None);
    assert!(valid(&h.0, &json!({"none": true})).is_ok());
    assert_eq!(valid(&h.0, &other).unwrap_err().code, 409);
}

#[test]
fn nested_folders_of_one_name_are_one_place() {
    let h = home();
    make(&h.0, "Projects/toon", "");
    make(&h.0, "Projects/toon/toon", "Package.swift");
    let mut f = Finds::new(&h.0);
    for p in ["Projects/toon", "Projects/toon/toon"] {
        f.add(&h.0.home.join(p).to_string_lossy(), "이름 일치", 1, |_| true);
    }
    let got = f.places();
    assert_eq!(got.iter().map(|f| f.path.clone()).collect::<Vec<_>>(), [h.0.home.join("Projects/toon/toon")]);
}

#[test]
fn the_picker_shows_near_names() {
    let (h, s) = (home(), memory_store());
    let p = make(&h.0, "Projects/dotori-web", "package.json");
    let looks = look::Looks::default();
    let look = Look { s: &s, g: &h.0, looks: &looks, again: true };
    let got = look.browse("dotori", &Spot::default());
    assert_eq!((got.rows[0].path.clone(), got.rows[0].via), (p, "비슷한 이름"));
    assert!(look.browse("~/없는 곳", &Spot::default()).denied);
}
