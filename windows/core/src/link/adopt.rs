//! 옛 plop(server/link.py)의 연결 열쇠와 짝지은 폰을 넘겨받는다. 폰은 이 열쇠로 PC 를 알아봐서, 넘겨받으면 다시 짝짓지 않아도 된다.
//! 두 plop 이 같은 열쇠로 함께 켜져 있으면 중계가 나중에 붙은 쪽만 남긴다. 그래서 옛 plop 을 끈 뒤에만 넘겨받는다(부르는 쪽이 지킨다).
use super::devices::{Device, Devices, Push};
use super::home::{self, Home};
use super::noise;
use crate::prelude::*;
use serde::Deserialize;
use std::path::Path;

const NONE: &str = "옛 plop 에 이어 둔 폰이 없어요.";

fn read(dir: &Path, name: &str) -> Value {
    std::fs::read_to_string(dir.join("link").join(name)).map(|s| parse(&s)).unwrap_or(Value::Null)
}

/// 폰 하나와 그 알림 열쇠. 빈 칸(null)은 없는 것으로 친다.
fn device(raw: &Value) -> Option<(Device, Option<Push>)> {
    let cells: Map<String, Value> = raw.as_object()?.iter().filter(|(_, v)| !v.is_null()).map(|(k, v)| (k.clone(), v.clone())).collect();
    let d = Device::deserialize(Value::Object(cells)).ok().filter(|d| !d.id.is_empty() && noise::raw32(&d.key).is_some())?;
    let push = Push::deserialize(&raw["push"]).ok().filter(|p| noise::raw32(&p.key).is_some());
    Some((d, push.map(|p| Push { url: p.url.filter(|u| u.starts_with("https://")), ..p })))
}

fn devices(old: &Path) -> Vec<(Device, Option<Push>)> {
    read(old, "devices.json")["devices"].as_array().into_iter().flatten().filter_map(device).collect()
}

/// 옛 자료 폴더에 짝지은 폰의 이름.
pub fn phones(old: &Path) -> Vec<String> {
    devices(old).into_iter().map(|(d, _)| d.name).collect()
}

/// 넘겨받아 data 에 적고 폰의 이름을 준다. dry 면 보기만 한다. 다시 켜야 쓰인다.
pub fn adopt(old: &Path, data: &Path, dry: bool) -> Result<Vec<String>, String> {
    let keys = read(old, "keys.json");
    let (Some(key), Some(room)) = (noise::raw32(st(&keys["mac"])), noise::raw32(st(&keys["room"]))) else {
        return Err(NONE.into());
    };
    let theirs = devices(old);
    if theirs.is_empty() {
        return Err(NONE.into());
    }
    let mine = read(data, "devices.json")["devices"].as_array().map_or(0, Vec::len);
    if mine > 0 && st(&read(data, "home.json")["id"]) != noise::room(&room) {
        return Err("이 plop 에 따로 이어 둔 폰이 있어요. 그 폰을 끊은 뒤에 다시 해 주세요.".into());
    }
    let names = theirs.iter().map(|(d, _)| d.name.clone()).collect();
    if dry {
        return Ok(names);
    }
    let mut both = [0; 64];
    both[..32].copy_from_slice(&key);
    both[32..].copy_from_slice(&room);
    let home = Home::adopt(data, &both, &home::Kept).map_err(|e| format!("폰 연결 열쇠를 적지 못했어요: {e}"))?;
    let mut all = Devices::load(data.join("link").join("devices.json"), &home.secret);
    let known: Vec<String> = all.list.iter().map(|d| d.id.clone()).collect();
    for (d, push) in theirs.into_iter().filter(|(d, _)| !known.contains(&d.id)) {
        let id = d.id.clone();
        all.list.push(d);
        all.set_push(&id, push);
    }
    all.save();
    Ok(names)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::temp;

    /// 옛 plop 이 두 열쇠로 정한 이름과 공개 열쇠(server/linkcrypto.py 로 셈한 값). 폰은 이것으로 PC 를 알아본다.
    const ROOM: &str = "noz3icqhcfaqlusg6ed4i57cho";
    const PUBLIC: &str = "pOCSkrZRwni5dyxWn1-puxPZBrRqtoyd-dwrRAn4ogk";

    fn old(devices: Value) -> std::path::PathBuf {
        let dir = temp::folder("adopt");
        let put = |name: &str, v: Value| write_file(&dir.join("link").join(name), v.to_string().as_bytes()).unwrap();
        put("keys.json", json!({"v": 1, "mac": noise::b64(&[1; 32]), "room": noise::b64(&[2; 32])}));
        put("devices.json", json!({"v": 1, "devices": devices}));
        dir
    }

    fn phone(id: &str) -> Value {
        json!({"id": id, "pub": noise::b64(&[3; 32]), "name": "부엌 폰", "kind": "iphone", "app": "3.4", "lang": "ko", "added": 1, "seen": 2, "via": null,
            "push": {"id": "p", "key": noise::b64(&[9; 32]), "url": "http://10.0.0.1/a"}})
    }

    #[test]
    fn a_phone_finds_the_same_computer_after_the_move() {
        let data = temp::data("adopt");
        assert_eq!(adopt(&old(json!([phone("a")])), &data, false).unwrap(), ["부엌 폰"]);
        let home = Home::open(&data, &home::Kept);
        assert_eq!((home.room.as_str(), noise::b64(&home.public).as_str(), home.copy, home.fresh), (ROOM, PUBLIC, false, false));
        assert_eq!(home.token, [2; 32]);
        let mut kept = Devices::load(data.join("link").join("devices.json"), &home.secret);
        let push = kept.get("a").unwrap().push.clone().unwrap();
        assert_eq!((push.key, push.url), (noise::b64(&[9; 32]), None), "잠기지 않은 주소로는 보내지 않는다");
    }

    #[test]
    fn phones_of_this_plop_are_not_thrown_away() {
        let data = temp::data("adopt");
        let none = temp::folder("adopt-none");
        assert!(adopt(&none, &data, false).is_err() && adopt(&old(json!([])), &data, false).is_err(), "이어 둔 폰이 없다");
        let mine = Home::open(&data, &home::Kept);
        write_file(&data.join("link").join("devices.json"), json!({"devices": [phone("mine")]}).to_string().as_bytes()).unwrap();
        assert!(adopt(&old(json!([phone("a")])), &data, false).unwrap_err().contains("따로 이어 둔 폰"));
        assert_eq!(Home::open(&data, &home::Kept).room, mine.room);
    }
}
