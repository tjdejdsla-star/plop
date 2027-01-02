//! 붙는 것이 지켜야 할 약속(server/tests/extend_1210_test.py 와 같은 것).
use super::{connect, newer, pack, servers, Live};
use crate::prelude::*;
use crate::testing::{without_english, Plop};
use crate::threads::inbox;
use crate::{conf, temp};

const SKILL: &str = "---\nname: tidy\ndescription: 메모를 정리하는 법\n---\n# 정리\n제목 아래에 세 줄로.";

/// 붙여 보는 자리.
struct Home(Plop);

impl Home {
    fn new() -> Home {
        temp::data("extend");
        let h = Home(Plop::new());
        h.status(&[]);
        h
    }

    fn s(&self) -> &Store {
        self.0.store()
    }

    fn get(&self, path: &str) -> Value {
        self.0.call("GET", path, Value::Null).unwrap()
    }

    fn post(&self, path: &str, body: Value) -> Result<Value, u16> {
        self.0.call("POST", path, body)
    }

    /// AI 도구가 알려 준 MCP 상태.
    fn status(&self, rows: &[(&str, &'static str)]) {
        let live = self.0.app.of::<Live>();
        let mut s = live.servers.lock();
        (s.at, s.rows) = (now(), Some(rows.iter().map(|(n, st)| (n.to_string(), *st)).collect()));
    }

    fn add(&self, text: &str) -> Value {
        self.post("/extend/add", json!({"text": text})).unwrap()["staged"].clone()
    }

    fn attach(&self, staged: &Value) -> Value {
        self.post(&format!("/extend/add/{}/attach", st(&staged["id"])), Value::Null).unwrap()
    }

    fn item(&self, id: &str) -> Option<Value> {
        self.get("/extend")["items"].as_array().unwrap().iter().find(|i| i["id"] == id).cloned()
    }

    fn cards(&self) -> Vec<Value> {
        self.get("/extend")["cards"].as_array().unwrap().clone()
    }

    /// 내 차례에 오른 것.
    fn needs(&self) -> Vec<Value> {
        inbox::brief(self.s()).me.iter().map(|t| t["need"].clone()).collect()
    }
}

#[test]
fn a_received_skill_waits_for_my_word_before_it_is_attached() {
    let h = Home::new();
    let got = h.add(SKILL);
    assert_eq!((st(&got["kind"]), st(&got["name"]), st(&got["state"]), st(&got["needs"])), ("skills", "tidy", "draft", "read"));
    assert!(h.item("bundle:tidy").is_none());
    let need = &h.needs()[0];
    assert_eq!((st(&need["kind"]), st(&need["step"])), ("extend_add", "추가할지 고르기"));
    let press = need["acts"][0]["call"]["path"].as_str().unwrap().to_string();
    let out = h.post(&press, json!({})).unwrap();
    assert_eq!((st(&out["staged"]["state"]), st(&out["item"]["id"]), &out["item"]["on"]), ("attached", "bundle:tidy", &json!(true)));
    assert!(h.needs().is_empty() && h.cards().is_empty());
    assert_eq!(h.post(&press, json!({})), Err(409));
    assert!(pack::root().join("tidy/skills/tidy/SKILL.md").is_file());

    let off = h.post("/extend/bundle:tidy", json!({"on": false})).unwrap();
    assert_eq!(off["item"]["on"], false);
    let gone = h.post("/extend/bundle:tidy/delete", Value::Null).unwrap();
    assert_eq!((&gone["ok"], st(&gone["deleted"]), st(&gone["where"])), (&json!(true), "bundle:tidy", "휴지통"));
    assert!(h.item("bundle:tidy").is_none() && !pack::root().join("tidy").exists());
    assert_eq!(h.post("/extend/bundle:tidy", json!({"on": true})), Err(404));
}

#[test]
fn what_i_turn_down_leaves_nothing_behind() {
    let h = Home::new();
    let got = h.add(SKILL);
    let id = st(&got["id"]);
    assert!(conf::data().join("extend/staging").join(id).is_dir());
    assert_eq!(h.post(&format!("/extend/add/{id}/drop"), Value::Null).unwrap()["staged"]["state"], "dropped");
    assert!(!conf::data().join("extend/staging").join(id).exists() && h.needs().is_empty());
    assert_eq!(h.post(&format!("/extend/add/{id}/attach"), Value::Null), Err(409));
    assert_eq!(h.0.call("GET", "/extend/add/none", Value::Null), Err(404));
    for bad in [json!({}), json!({"text": "안녕하세요"}), json!({"url": "http://a.example/x.zip"}), json!({"path": "../../etc"})] {
        assert_eq!(h.post("/extend/add", bad.clone()), Err(400), "{bad}");
    }
}

#[test]
fn a_received_server_keeps_its_key_out_of_every_answer() {
    let h = Home::new();
    let conf = json!({"mcpServers": {"maps": {"command": "npx", "args": ["-y", "maps"], "env": {"MAPS_KEY": "sk-very-secret"}}}});
    let got = h.add(&conf.to_string());
    assert_eq!((st(&got["kind"]), st(&got["needs"]), st(&got["needs_label"])), ("mcp", "run", "명령 실행하기"));
    let out = h.attach(&got);
    assert_eq!(st(&out["item"]["id"]), "bundle:maps");
    let seen = format!("{got}{out}{}{}{}", h.get("/extend"), h.get("/extend/bundle:maps/log"), h.get("/extend/mcp/pick?scope=job:1"));
    assert!(!seen.contains("secret") && seen.contains("maps"));
    assert_eq!(h.get("/extend/mcp/pick")["items"], json!([{"name": "maps", "use": null, "off": false}]));
    h.post("/extend/bundle:maps/delete", Value::Null).unwrap();
    assert!(crate::os::secret_get("mcp-maps").is_none());
}

#[test]
fn a_received_addon_with_commands_comes_switched_off() {
    let h = Home::new();
    let quiet = h.attach(&h.add(&json!({"name": "아침 인사", "prompt": "인사해 줘"}).to_string()));
    assert_eq!(quiet["item"]["on"], true, "{quiet}");
    let loud = h.attach(&h.add(&json!({"name": "loud", "on": true, "prompt": "정리해 줘", "apply": ["go"]}).to_string()));
    assert_eq!((&loud["item"]["on"], &loud["item"]["outside"], st(&loud["item"]["needs"])), (&json!(false), &json!(true), "run"));
    let on = h.post(&format!("/extend/{}", st(&loud["item"]["id"])), json!({"on": true})).unwrap();
    assert!(on["item"]["on"] == true && truthy(&on["item"]["warn"]), "{on}");
}

#[test]
fn a_service_is_connected_by_me_and_noticed_by_plop() {
    let h = Home::new();
    let out = h.post("/extend/connect", json!({"text": "노션 연결해 줘"})).unwrap();
    assert_eq!((st(&out["state"]), st(&out["card"]["acts"][0]["url"])), ("install", connect::LOGIN));
    assert_eq!(st(&h.needs()[0]["step"]), "연결하기");
    h.post("/extend/connect", json!({"service": "notion"})).unwrap();
    assert_eq!(h.cards().len(), 1);
    h.status(&[("claude.ai Notion", "ready")]);
    connect::settle(&h.0.app);
    assert!(h.cards().is_empty() && h.needs().is_empty());
    let item = h.item("mcp:claude.ai_Notion").unwrap();
    assert_eq!((st(&item["name"]), st(&item["state"]), &item["can"]["toggle"]), ("Notion", "ready", &json!(false)));
    assert_eq!(h.post("/extend/connect", json!({"text": "아무거나"})), Err(400));
    assert_eq!(h.post("/extend/connect/none/check", Value::Null), Err(404));
}

#[test]
fn a_new_version_is_told_once_and_fetched_when_i_ask() {
    let h = Home::new();
    let note = json!({"received": true, "kind": "skills", "git": "https://git.example/a/tool.git", "commit": "old", "paths": []});
    write_file(&pack::root().join("tool").join(pack::NOTE), note.to_string().as_bytes()).unwrap();
    newer::check(&h.0.app, &|_| Some("new".into()));
    assert_eq!(h.item("bundle:tool").unwrap()["update"], true);
    assert_eq!(h.cards()[0]["acts"][0]["call"]["path"], "/extend/bundle:tool/update");
    h.post("/extend/updates/later", Value::Null).unwrap();
    newer::check(&h.0.app, &|_| Some("new".into()));
    assert!(h.cards().is_empty());
    newer::check(&h.0.app, &|_| None);
    assert_eq!(h.item("bundle:tool").unwrap()["update"], true);
    newer::check(&h.0.app, &|_| Some("old".into()));
    assert_eq!(h.item("bundle:tool").unwrap()["update"], false);
    assert_eq!(h.post("/extend/bundle:none/update", Value::Null), Err(404));
}

#[test]
fn my_own_things_are_in_the_same_list_and_can_be_sent_as_one_file() {
    let h = Home::new();
    let home = conf::ai_home();
    write_file(&home.join(".claude/skills/tidy/SKILL.md"), SKILL.as_bytes()).unwrap();
    write_file(&home.join(".claude/skills/tidy/.env"), b"KEY=sk-secret").unwrap();
    write_file(&home.join(".claude.json"), json!({"mcpServers": {"notes": {"command": "a", "env": {"K": "sk-secret"}}}}).to_string().as_bytes()).unwrap();
    let ids: Vec<String> = h.get("/extend")["items"].as_array().unwrap().iter().map(|i| st(&i["id"]).to_string()).collect();
    for id in ["skill:tidy", "mcp:notes", "lang:ko", "lang:en", "ai:claude", "bundle:docs"] {
        assert!(ids.iter().any(|i| i == id), "{id} {ids:?}");
    }
    assert_eq!(h.post("/extend/skill:tidy", json!({"on": true})).unwrap()["item"]["on"], true);
    assert_eq!(h.post("/extend/mcp:notes", json!({"on": false})).unwrap()["item"]["on"], false);
    assert_eq!(servers::off(), ["notes"]);
    assert_eq!(h.post("/extend/mcp:notes/delete", Value::Null), Err(403));
    assert_eq!(h.post("/extend/lang:ko", json!({"on": false})), Err(403));
    assert_eq!(h.post("/extend/bad", json!({"on": true})), Err(400));
    let sent = h.get("/extend/skill:tidy/export?check=1");
    assert_eq!(sent["check"], json!({"name": true, "commands": false, "skipped": [".env"]}));
    assert!(!h.get("/extend").to_string().contains("secret"));
}

#[test]
fn an_ai_can_be_put_away_but_never_the_last_one() {
    let h = Home::new();
    let names: Vec<String> = crate::engines::confs().iter().filter(|(_, c)| !truthy(&c["off"])).map(|(n, _)| n.clone()).collect();
    for n in &names[1..] {
        assert_eq!(h.post(&format!("/extend/ai:{n}"), json!({"on": false})).unwrap()["item"]["on"], false);
    }
    assert_eq!(h.post(&format!("/extend/ai:{}", names[0]), json!({"on": false})), Err(403));
    h.post(&format!("/extend/ai:{}", names[1]), json!({"on": true})).unwrap();
    assert_eq!(h.post("/extend/ai:claude/delete", Value::Null), Err(403));
}

#[test]
fn an_english_screen_shows_no_korean() {
    let h = Home::new();
    h.post("/extend/connect", json!({"service": "calendar"})).unwrap();
    h.add(&json!({"mcpServers": {"maps": {"command": "x", "headers": {"A": "b"}}}}).to_string());
    let mut said: Vec<String> = h.needs().iter().flat_map(|n| [st(&n["text"]).to_string(), st(&n["sub"]).to_string(), st(&n["step"]).to_string()]).collect();
    said.extend(h.get("/extend")["items"].as_array().unwrap().iter().filter(|i| i["kind"] != "skill").map(|i| st(&i["about"]).to_string()));
    said.extend(h.s().q("SELECT text FROM talk", []).iter().map(|r| r.s("text").to_string()));
    assert_eq!(without_english(said), Vec::<String>::new());
}
