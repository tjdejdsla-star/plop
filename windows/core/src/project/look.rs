//! 프로젝트의 그림과 색(server/projhome.py 의 icon_path·look). 정해 둔 그림이 없으면 폴더에서 찾는다.
use super::{fit, folders, rules};
use crate::http::FileReply;
use crate::os;
use crate::prelude::*;
use crate::result::files::PICTURE_CSP;
use std::path::{Path, PathBuf};

const HEAVY: u64 = 2 * 1024 * 1024;
const TRY: [&str; 18] = [
    "icon.png",
    "logo.png",
    "logo.svg",
    "icon.svg",
    "favicon.png",
    "favicon.ico",
    "public/favicon.png",
    "public/favicon.ico",
    "public/logo.png",
    "public/logo.svg",
    "static/favicon.png",
    "assets/icon.png",
    "assets/logo.png",
    "web/favicon.png",
    "app/favicon.ico",
    "src/app/favicon.ico",
    ".github/logo.png",
    "docs/logo.png",
];

fn weight(p: &Path) -> Option<u64> {
    std::fs::metadata(p).ok().filter(std::fs::Metadata::is_file).map(|m| m.len())
}

fn icon(s: &Store, name: &str) -> Option<PathBuf> {
    let mine = PathBuf::from(st(&rules::own(name)["icon"]));
    if mine.is_file() && fit::picture(&mine).is_some() {
        return Some(mine);
    }
    folders::here(s, name).iter().find_map(|d| {
        let usual = TRY.iter().map(|t| d.join(t)).find(|p| weight(p).is_some_and(|n| n < HEAVY));
        usual.or_else(|| app_icon(d))
    })
}

/// Xcode 앱의 아이콘 가운데 가장 큰 것.
fn app_icon(dir: &Path) -> Option<PathBuf> {
    if os::asks_first(dir) {
        return None;
    }
    let kids = |d: &Path| -> Vec<PathBuf> { std::fs::read_dir(d).into_iter().flatten().flatten().map(|e| e.path()).collect() };
    let near = kids(dir).into_iter().filter(|p| p.is_dir());
    let sets = near.flat_map(|d| std::iter::once(d.clone()).chain(kids(&d).into_iter().filter(|p| p.is_dir())));
    let icons = sets.flat_map(|d| kids(&d.join("Assets.xcassets/AppIcon.appiconset"))).filter(|p| ext(p) == "png");
    icons.filter_map(|p| Some((weight(&p).filter(|n| *n < HEAVY)?, p))).max().map(|x| x.1)
}

pub fn picture(app: &A, rq: &Rq) -> Res {
    let found = icon(&app.store, &rules::named(rq.s(0))).and_then(|p| Some((fit::picture(&p)?, p)));
    let Some((ctype, path)) = found else { return bad(404, "아이콘이 없어요.") };
    let headers = vec![("Cache-Control", "max-age=300".into()), ("Content-Security-Policy", PICTURE_CSP.into())];
    Ok(Reply::File(FileReply { path, ctype: ctype.into(), headers }))
}

/// 목록 화면이 한 번에 읽는 것: 폴더, 그림이 있는지, 색.
pub fn all(app: &A, _: &Rq) -> Res {
    let s = &app.store;
    let mut names: Vec<String> = rules::all().into_iter().map(|(name, _)| name).collect();
    let known = s.q("SELECT name FROM projects", []).into_iter().map(|r| r.s("name").to_string());
    names.extend(known.filter(|n| !rules::all().contains_key(n)));
    let one = |name: String| {
        let (mine, dirs) = (rules::own(&name), folders::bound(s, &name));
        let color = st(&mine["color"]);
        let plain = dirs.is_empty() && color.is_empty() && st(&mine["icon"]).is_empty();
        let look = json!({
            "dir": dirs.first().map_or("", String::as_str), "dirs": dirs.get(1..).unwrap_or(&[]), "icon": !plain && icon(s, &name).is_some(), "color": color,
        });
        (!plain).then_some((name, look))
    };
    Ok(json!({"items": names.into_iter().filter_map(one).collect::<Map<_, _>>()}).into())
}
