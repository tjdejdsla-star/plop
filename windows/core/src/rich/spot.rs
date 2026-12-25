//! 곳의 주소·전화와 지도 그림을 찾고, 후보 사진의 속을 본다(server/tools/places).
//! Mac 의 지도와 눈은 Swift 로만 부를 수 있어 본체 옆의 작은 프로그램(windows/places)이 한다. 그것이 없으면 사진과 지도 앱으로 여는 주소만 붙는다.
use crate::os::proc;
use crate::prelude::*;
use crate::threads::find;
use crate::{conf, toolkit};
use std::path::{Path, PathBuf};
use std::process::Command;
use std::time::Duration;

/// 사진 하나의 [글자가 덮은 넓이, 사진이 아닌 정도, 풍경보다 사람이 앞서는 정도]
pub(super) type Look = [f64; 3];

pub(super) fn tool() -> Option<PathBuf> {
    toolkit::beside("plop-places", "PLOP_PLACES")
}

/// 이름마다 찾은 곳과, 모두를 담은 지도 한 벌. 지도의 핀은 names 의 차례로 센다.
#[derive(Default)]
pub(super) struct Spots {
    pub places: Vec<Value>,
    pub map: Option<Value>,
}

pub(super) fn find(tool: &Path, names: &[String], wait: Duration) -> Spots {
    let dir = conf::attach_dir().join("웹사진");
    let stem = dir.join(format!("지도-{}", head(&sha256_hex(names.join("\n").as_bytes()), 20)));
    let _ = std::fs::create_dir_all(&dir); // 못 만들면 지도 없이 온다
    let got = ask(tool, &json!({"places": names, "map": stem}), wait);
    let url = |key: &str| Some(find::one(Path::new(got["map"][key].as_str()?))?["url"].clone());
    let map = url("light").zip(url("dark")).map(|(light, dark)| json!({"light": light, "dark": dark, "pins": got["map"]["pins"]}));
    Spots { places: got["places"].as_array().cloned().unwrap_or_default(), map }
}

/// 줄마다 사진마다의 속. 보지 못했으면 빈 목록.
pub(super) fn look(tool: &Path, rows: &[Vec<PathBuf>], wait: Duration) -> Vec<Vec<Look>> {
    serde_json::from_value(ask(tool, &json!({"pics": rows}), wait)["seen"].take()).unwrap_or_default()
}

fn ask(tool: &Path, what: &Value, wait: Duration) -> Value {
    let out = proc::output(&mut Command::new(tool), Some(what.to_string().as_bytes()), wait);
    out.ok().filter(|o| o.ok()).and_then(|o| serde_json::from_str(&o.out).ok()).unwrap_or_default()
}

/// 지도 앱으로 여는 주소: 우리나라는 카카오맵, 바깥은 Apple 지도. 자리를 모르면 이름으로 찾는 화면.
pub(super) fn link(name: &str, place: &Value) -> String {
    let named = Some(st(&place["name"])).filter(|n| !n.is_empty()).unwrap_or(name);
    match (place["lat"].as_f64(), place["lon"].as_f64()) {
        (Some(lat), Some(lon)) if place["abroad"] == true => format!("https://maps.apple.com/?ll={lat:.6},{lon:.6}&q={}", url_part(named)),
        (Some(lat), Some(lon)) => format!("https://map.kakao.com/link/map/{},{lat:.7},{lon:.7}", url_part(&named.replace(',', " "))),
        _ => format!("https://map.kakao.com/link/search/{}", url_part(name)),
    }
}
