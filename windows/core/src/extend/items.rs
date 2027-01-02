//! 붙은 것 모두의 한 목록과 켜고 끄기, 지우기. 번호는 "갈래:이름" 이다(addon:u1, bundle:docs, skill:tidy, mcp:notes, lang:en, ai:claude).
use super::{card, connect, look, newer, pack, servers, shelf, Live};
use crate::os;
use crate::prelude::*;
use crate::{addons, engines, i18n};

const LOGGED_OUT: &str = "로그인이 풀렸어요. 다시 이어 주세요.";

/// 목록의 한 줄.
#[derive(Default)]
pub struct Item {
    /// 화면의 갈래: addon, tool, plugin, skills, mcp, skill, lang, ai
    kind: String,
    pub id: String,
    name: String,
    about: String,
    /// plop, 받음, 내 것, 사용자
    from: &'static str,
    on: bool,
    /// ready, install, login, broken
    state: &'static str,
    /// 필요한 권한
    needs: String,
    last_fail: Option<String>,
    toggle: bool,
    delete: bool,
    /// 있을 때만 싣는 칸
    more: Map<String, Value>,
}

impl Item {
    pub fn json(&self, s: &Store) -> Value {
        let mut d = json!({
            "kind": self.kind, "id": self.id, "name": head(&one_line(&self.name), 60), "about": head(&one_line(&self.about), 200), "from": self.from,
            "on": self.on, "state": self.state, "needs": self.needs, "last_fail": self.last_fail.as_ref().map(|f| head(&one_line(f), 200)),
            "update": newer::waiting(s).contains_key(&self.id), "can": {"toggle": self.toggle, "delete": self.delete},
        });
        for (k, v) in self.more.iter().filter(|(_, v)| truthy(v)) {
            d[k] = v.clone();
        }
        d
    }

    /// 붙였지만 켜야 도는 기능인가.
    pub fn off_addon(&self) -> bool {
        self.id.starts_with("addon:") && !self.on
    }
}

/// 이름을 번호에 쓸 수 있는 글자만으로.
fn word(name: &str) -> String {
    name.chars().take(80).map(|c| if c.is_ascii_alphanumeric() || "_.-".contains(c) { c } else { '_' }).collect()
}

fn text(v: Option<&'static str>) -> Option<String> {
    v.map(String::from)
}

pub fn all(app: &A) -> Vec<Item> {
    [addon_items(app), pack_items(app), skill_items(), server_items(app), language_items(), ai_items()].into_iter().flatten().collect()
}

pub fn find(app: &A, id: &str) -> Option<Item> {
    all(app).into_iter().find(|i| i.id == id)
}

fn addon_items(app: &A) -> Vec<Item> {
    let one = |a: &addons::Addon| {
        let (p, last) = (a.public(app), app.store.get(&addons::last_key(&a.id)));
        let about = [st(&p["about"]), a.prompt.lines().next().unwrap_or("")].into_iter().find(|t| !t.is_empty()).unwrap_or("").to_string();
        let fail = a.error.clone().or_else(|| (last["ok"] == false).then(|| st(&last["note"]).to_string()));
        Item {
            kind: if a.tool() { "tool" } else { "addon" }.into(),
            id: format!("addon:{}", a.id),
            name: a.name.clone(),
            about,
            from: if truthy(&a.conf["source"]) { "받음" } else { "내 것" },
            on: a.on(&app.store),
            state: if a.error.is_some() { "broken" } else { "ready" },
            needs: st(&p["needs"]["id"]).into(),
            last_fail: fail,
            toggle: a.error.is_none(),
            delete: true,
            more: Map::from_iter([("commands".to_string(), json!(a.says())), ("outside".to_string(), json!(a.outside()))]),
        }
    };
    addons::load(&app.store).iter().map(one).collect()
}

fn skipped() -> Vec<String> {
    servers::words(&conf::get()["job_kit"]["skip"])
}

/// 받은 꾸러미와 MCP 서버, 그 아래에 아직 받지 않은 목록의 것.
fn pack_items(app: &A) -> Vec<Item> {
    let skip = skipped();
    let one = |name: &str, note: &Value, kind: &str, state| Item {
        kind: kind.into(),
        id: format!("bundle:{name}"),
        name: name.into(),
        about: st(&note["about"]).into(),
        from: "받음",
        on: !skip.iter().any(|s| s == name),
        state,
        needs: Some(st(&note["needs"])).filter(|n| !n.is_empty()).unwrap_or("read").into(),
        toggle: true,
        delete: true,
        more: Map::from_iter([("source".to_string(), note["from"].clone())]),
        ..Item::default()
    };
    let packs = pack::packs();
    let mut out = vec![Item {
        kind: "skills".into(),
        id: format!("bundle:{}", look::ID),
        name: look::NAME.into(),
        about: look::ABOUT.into(),
        from: "plop",
        on: look::on(),
        state: "ready",
        needs: "read".into(),
        toggle: true,
        ..Item::default()
    }];
    out.extend(packs.iter().map(|p| {
        let whole = pack::untouched(p);
        let mut i = one(&p.name, &p.note, if p.note["kind"] == "skills" { "skills" } else { "plugin" }, if whole { "ready" } else { "broken" });
        i.last_fail = (!whole).then(|| "다운로드한 뒤에 내용이 바뀌어 추가하지 않아요. 삭제하고 다시 다운로드해 주세요.".into());
        i
    }));
    out.extend(pack::servers().iter().map(|s| one(&s.name, &s.note, "mcp", servers::state_of(app, &s.name).unwrap_or("ready"))));
    let new = shelf::BOOKS.iter().filter(|b| !packs.iter().any(|p| p.name == b.name));
    out.extend(new.map(|b| Item {
        kind: "skills".into(),
        id: format!("bundle:{}", b.name),
        name: b.name.into(),
        about: b.about.into(),
        from: "plop",
        state: "install",
        needs: "read".into(),
        more: Map::from_iter([("source".to_string(), json!(b.git.trim_end_matches(".git")))]),
        ..Item::default()
    }));
    out
}

fn skill_items() -> Vec<Item> {
    let one = |s: pack::Skill| Item {
        kind: "skill".into(),
        id: format!("skill:{}", word(&s.name)),
        about: s.about(),
        name: s.name,
        from: "내 것",
        on: s.on,
        state: "ready",
        needs: "read".into(),
        toggle: true,
        delete: s.on,
        ..Item::default()
    };
    pack::skills().into_iter().map(one).collect()
}

fn server_items(app: &A) -> Vec<Item> {
    let off = servers::off();
    let one = |name: &str, about: String, state: &'static str| Item {
        kind: "mcp".into(),
        id: format!("mcp:{}", word(name)),
        name: name.into(),
        about,
        from: "사용자",
        on: !off.iter().any(|o| o == name),
        state,
        needs: "run".into(),
        last_fail: text((state == "login").then_some(LOGGED_OUT)),
        toggle: true,
        more: Map::from_iter([("open".to_string(), if state == "login" { json!(connect::LOGIN) } else { Value::Null })]),
        ..Item::default()
    };
    let mut out: Vec<Item> = vec![];
    let mut add = |i: Item| {
        if !out.iter().any(|o| o.id == i.id) {
            out.push(i);
        }
    };
    for m in servers::of_claude() {
        let place = m.folder.map(|f| f.trim_end_matches(['/', '\\']).rsplit(['/', '\\']).next().unwrap_or("").to_string());
        let about = place.map_or("작업에 맞으면 연결해요".into(), |p| format!("프로젝트 {} 에서 쓰는 MCP", head(&p, 30)));
        add(one(&m.name, about, servers::state_of(app, &m.name).unwrap_or("ready")));
    }
    servers::of_codex().iter().for_each(|n| add(one(n, "Codex 에 연결된 MCP".into(), "ready")));
    let rows = app.of::<Live>().servers.lock().rows.clone().unwrap_or_default();
    rows.into_iter().filter_map(|(n, s)| from_account(&n, s)).for_each(add);
    out
}

/// AI 계정에 이어진 커넥터. 여기서 끄지 못하고, 필요한 일에만 저절로 붙는다.
fn from_account(name: &str, state: &'static str) -> Option<Item> {
    let base = Item { kind: "mcp".into(), id: format!("mcp:{}", word(name)), from: "사용자", state, needs: "read".into(), ..Item::default() };
    if let Some(short) = name.strip_prefix("claude.ai ") {
        let open = if ["login", "install"].contains(&state) { json!(connect::LOGIN) } else { Value::Null };
        return Some(Item {
            name: short.into(),
            about: "claude.ai 커넥터(외부 연결 작업에서 켜요)".into(),
            on: conf::get()["job_kit"]["claudeai"] != "off",
            last_fail: text((state == "login").then_some(LOGGED_OUT)),
            more: Map::from_iter([("open".to_string(), open)]),
            ..base
        });
    }
    let short = name.strip_prefix("plugin:").filter(|_| connect::named(name).is_some())?.rsplit(':').next()?.to_string();
    Some(Item {
        name: short,
        about: "Claude 플러그인 MCP(plop 일에는 붙지 않아요)".into(),
        last_fail: text((state == "login").then_some("로그인이 필요해요.")),
        ..base
    })
}

fn language_items() -> Vec<Item> {
    let own = |code: &str| conf::data().join("locales").join(format!("{code}.json")).is_file();
    let one = |(code, name, base): (String, String, bool)| Item {
        kind: "lang".into(),
        id: format!("lang:{code}"),
        name,
        about: if base && own(&code) { "언어 사전 (내가 추가한 단어 포함)".into() } else { "언어 사전".into() },
        from: if base { "plop" } else { "내 것" },
        on: true,
        state: "ready",
        needs: "read".into(),
        delete: !base,
        ..Item::default()
    };
    i18n::languages().into_iter().map(one).collect()
}

fn ai_items() -> Vec<Item> {
    let one = |(name, c): (String, Value)| {
        let (off, e) = (truthy(&c["off"]), engines::get(&name));
        let mut all = c.clone();
        all["off"] = Value::Null;
        Item {
            kind: "ai".into(),
            id: format!("ai:{}", word(&name)),
            name: engines::name_of(&name, &all),
            about: format!("{} 종류 AI", st(&c["type"])),
            from: if engines::built_in(&name) { "plop" } else { "사용자" },
            on: !off,
            state: match e {
                _ if off => "ready",
                None => "broken",
                Some(e) if e.available() => "ready",
                Some(_) => "install",
            },
            needs: "run".into(),
            toggle: true,
            delete: !engines::built_in(&name),
            more: Map::from_iter([("detail".to_string(), json!(true))]),
            ..Item::default()
        }
    };
    engines::confs().into_iter().map(one).collect()
}

// ---------------------------------------------------------------- 고치기
fn parts(id: &str) -> Result<(&str, &str), Bad> {
    let kinds = ["addon", "bundle", "skill", "mcp", "lang", "ai"];
    let ok = |n: &str| (1..=80).contains(&n.len()) && n.chars().all(|c| c.is_ascii_alphanumeric() || "_.@-".contains(c));
    id.split_once(':').filter(|(k, n)| kinds.contains(k) && ok(n)).ok_or(Bad::new(400, "모르는 항목이에요."))
}

fn must(app: &A, id: &str) -> Result<Item, Bad> {
    parts(id)?;
    find(app, id).ok_or(Bad::new(404, "그런 항목이 없어요."))
}

/// 설정의 이름 목록에서 넣거나 뺀다.
fn mark(key: &str, name: &str, has: bool) -> Result<(), Bad> {
    let mut all = servers::words(&conf::get()["job_kit"][key]);
    all.retain(|n| n != name);
    all.extend(has.then(|| name.to_string()));
    all.sort();
    conf::patch("job_kit", json!({key: all})).map_err(|e| Bad::new(500, e))
}

pub fn set_on(app: &A, id: &str, on: bool) -> Result<Value, Bad> {
    let item = must(app, id)?;
    if !item.toggle {
        return bad(403, "이건 켜고 끌 수 없어요.");
    }
    let (kind, name) = parts(id)?;
    let mut warn = None;
    match kind {
        "addon" => warn = addons::update(&app.store, name, &json!({"on": on}))?,
        "bundle" => mark("skip", name, !on)?,
        "mcp" => mark("mcp_off", &item.name, !on)?,
        "skill" => pack::use_skill(&item.name, on).map_err(|e| Bad::new(500, format!("내 스킬을 옮겨 담지 못했어요: {e}")))?,
        _ => ai_on(name, on)?,
    }
    app.store.changed();
    let mut out = find(app, id).map(|i| i.json(&app.store)).unwrap_or_default();
    if let Some(w) = warn {
        out["warn"] = json!(w);
    }
    Ok(out)
}

fn ai_on(name: &str, on: bool) -> Result<(), Bad> {
    let others = engines::confs().iter().any(|(n, c)| n != name && !truthy(&c["off"]));
    if !on && !others {
        return bad(403, "마지막 AI 는 끌 수 없어요.");
    }
    let mut all = conf::get()["engines"].as_object().cloned().unwrap_or_default();
    let mine = all.entry(name).or_insert_with(|| json!({}));
    if let Some(m) = mine.as_object_mut() {
        m.shift_remove("off");
        m.extend((!on).then(|| ("off".to_string(), json!(true))));
    }
    conf::save(json!({"engines": all})).map_err(|e| Bad::new(500, e))
}

pub fn delete(app: &A, id: &str) -> Result<Value, Bad> {
    let item = must(app, id)?;
    if !item.delete {
        return bad(403, "plop 에 기본으로 포함된 항목이라 삭제할 수 없어요. 끄면 사용하지 않아요.");
    }
    let (kind, name) = parts(id)?;
    let broke = |e: String| Bad::new(500, format!("지우지 못했어요: {e}"));
    let place = match kind {
        "addon" => addons::delete(app, name).map(|()| "최근 삭제된 항목")?,
        "bundle" if pack::root().join(name).is_dir() => os::trash(&pack::root().join(name)).map(|()| "휴지통").map_err(broke)?,
        "bundle" => pack::drop_server(name).map(|()| "휴지통").map_err(broke)?,
        "skill" => {
            pack::use_skill(&item.name, false).map(|()| "작업에 연결하던 것만 해제했어요(원래 스킬 폴더는 그대로예요)").map_err(|e| broke(e.to_string()))?
        }
        "lang" => os::trash(&conf::data().join("locales").join(format!("{name}.json"))).map(|()| "휴지통").map_err(broke)?,
        _ => forget_ai(name)?,
    };
    mark("skip", name, false)?;
    newer::settle(&app.store, id);
    app.store.changed();
    Ok(json!({"ok": true, "deleted": id, "where": place}))
}

/// 더해 둔 AI 를 설정에서 뺀다.
fn forget_ai(name: &str) -> Result<&'static str, Bad> {
    let mut all = conf::get()["engines"].as_object().cloned().unwrap_or_default();
    all.shift_remove(name);
    conf::save(json!({"engines": all})).map(|()| "설정에서 뺐어요").map_err(|e| Bad::new(500, e))
}

/// 최근에 안 된 까닭들.
pub fn log(app: &A, id: &str) -> Result<Value, Bad> {
    let item = must(app, id)?;
    let (kind, name) = parts(id)?;
    let mut lines: Vec<String> = item.last_fail.iter().cloned().collect();
    if ["addon", "bundle", "mcp", "ai"].contains(&kind) {
        lines.extend(crate::logs::lines_with(name, 8));
    }
    let from = lines.len().saturating_sub(8);
    Ok(json!({"id": id, "lines": lines.split_off(from), "state": item.state}))
}

/// 화면의 목록 한 벌.
pub fn listing(app: &A) -> Value {
    let s = &app.store;
    servers::refresh(app, false);
    let items: Vec<Value> = all(app).iter().map(|i| i.json(s)).collect();
    let live = app.of::<Live>();
    let m = live.servers.lock();
    let at = Some(m.at as i64).filter(|t| *t > 0);
    json!({"items": items, "mcp": {"at": at, "busy": m.busy, "error": m.error}, "cards": card::open_cards(s).iter().map(card::public).collect::<Vec<_>>()})
}
