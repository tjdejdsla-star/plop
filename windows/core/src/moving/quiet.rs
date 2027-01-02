//! 스스로 도는 것을 모두 꺼 둔다. 옛 plop 이 아직 켜져 있으면 같은 알림과 일이 두 번 온다.
use super::old::Old;
use super::report::{add, Line};
use super::settings::Settings;
use super::tables::Seen;
use crate::prelude::*;
use crate::signals;

/// new 는 다 채운 새 기록, set 은 옮길 설정. 켜져 있던 것의 이름을 준다.
pub fn all(old: &Old, new: &Store, set: &Settings, seen: &Seen) -> Vec<Line> {
    let (mut talks, set, mut out) = (bots(set), &set.patch, vec![]);
    add(&mut out, Line::named("예약", seen.booked(new), "예약 목록에서 하나씩 켜 주세요."));
    add(&mut out, Line::named("내 기능", addons(old, new), "내 기능 화면에서 켜 주세요."));
    add(&mut out, Line::named("지켜보기", watching(old, new, &set.get("signals").cloned().unwrap_or_default()), "지켜보기 화면에서 켜 주세요."));
    add(&mut out, Line::named("꺼지면 알림 받기", guarded(new, set), "설정의 켜고 끄기에서 켜 주세요."));
    let search = set.get("suggest").cloned().unwrap_or_default();
    out.append(&mut talks);
    add(&mut out, Line::new("새 자료 찾아 오기", usize::from(searching(new, &search)), "하루 한 번 인터넷에서 찾던 것이에요. 메모 화면에서 켜 주세요."));
    out
}

/// 메신저는 자리를 이어받을 때도 꺼 둔다. 봇 키는 옮기지 않아 다시 넣어야 한다.
pub fn bots(set: &Settings) -> Vec<Line> {
    let mut out = vec![];
    let say = "두 plop 이 동시에 실행되면 봇에게 온 메시지가 나뉘어 전달돼요. 이전 plop 을 종료한 뒤 봇 키를 다시 입력해 연결해 주세요.";
    add(&mut out, Line::named("메신저", set.bots.clone(), say));
    out
}

fn object(v: Value) -> Map<String, Value> {
    v.as_object().cloned().unwrap_or_default()
}

fn addons(old: &Old, new: &Store) -> Vec<String> {
    const ON: &str = "addons_on";
    let (mut on, mut were) = (object(new.get(ON)), vec![]);
    for e in std::fs::read_dir(old.dir.join("addons")).into_iter().flatten().flatten() {
        let Ok(id) = e.file_name().into_string() else { continue };
        let Ok(text) = std::fs::read_to_string(e.path().join("addon.json")) else { continue };
        let conf = parse(&text);
        if on.get(&id).and_then(Value::as_bool).unwrap_or(conf["on"] != false) {
            were.push(conf["name"].as_str().unwrap_or(&id).to_string());
        }
        on.insert(id, json!(false));
    }
    new.set(ON, on);
    were.sort();
    were
}

/// 볼 것이 있던 것만 켜져 있었다고 친다. 서버는 적어 둔 주소가, 바깥 알림은 만들어 둔 키가 있어야 한다.
fn watching(old: &Old, new: &Store, file: &Value) -> Vec<String> {
    const CONF: &str = "signals_conf";
    let mut c = object(new.get(CONF));
    let mine = c.get("sources").cloned().unwrap_or_default();
    let some = |v: &Value| v.as_array().is_some_and(|a| !a.is_empty());
    let targets = some(&file["server"]["targets"]) || c.get("server_user").is_some_and(some) || some(&new.get("watch_controls"));
    let was = |id: &str| {
        let said = mine[id]["on"].as_bool().or(file[id]["on"].as_bool());
        match id {
            "server" => said.unwrap_or(true) && targets,
            "page" => said.unwrap_or(true) && new.n("SELECT COUNT(*) FROM watched WHERE state='on'", []) > 0,
            "github" => said.unwrap_or(old.get("born").is_null()),
            "hook" => said.unwrap_or(true) && truthy(&old.get("signals_hook_key_sha")),
            _ => said.unwrap_or(false),
        }
    };
    let were = signals::IDS.into_iter().filter(|id| was(id)).map(|id| signals::short(id).to_string()).collect();
    let mut off = object(mine.clone());
    for id in signals::IDS {
        let mut one = off.get(id).cloned().map(object).unwrap_or_default();
        one.insert("on".into(), json!(false));
        off.insert(id.into(), Value::Object(one));
    }
    c.insert("sources".into(), Value::Object(off));
    new.set(CONF, c);
    were
}

/// 꺼지면 알려 달라고 한 것(controls/watch.rs).
fn guarded(new: &Store, set: &Map<String, Value>) -> Vec<String> {
    const KEY: &str = "watch_controls";
    let all = set.get("controls").and_then(Value::as_array).cloned().unwrap_or_default();
    let name = |id: &str| all.iter().find(|c| c["id"] == id).and_then(|c| c["label"].as_str()).unwrap_or(id).to_string();
    let were = new.get(KEY).as_array().into_iter().flatten().filter_map(Value::as_str).map(name).collect();
    new.set(KEY, json!([]));
    were
}

fn searching(new: &Store, file: &Value) -> bool {
    const CONF: &str = "suggest_conf";
    let mut c = object(new.get(CONF));
    let was = match c.get("on").or(file.get("on")) {
        Some(v) => *v != false,
        None => c.get("off").or(file.get("off")) != Some(&json!(true)),
    };
    c.insert("on".into(), json!(false));
    new.set(CONF, c);
    was
}
