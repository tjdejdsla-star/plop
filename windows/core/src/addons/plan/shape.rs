//! AI 가 짠 안을 붙일 수 있는 꼴로 다듬고, 사람에게 보일 제안 한 장과 단추를 만든다.
use super::Plan;
use crate::addons::book::{self, Addon, LINKS};
use crate::addons::{desk, when};
use crate::prelude::*;

/// 화면과 약속한 이름: 명령이 필요해 PC 에서 만들어 붙이는 것
pub const BUILD: &str = "mac";

fn line(v: &Value, n: usize) -> String {
    head(&one_line(st(v)), n)
}

/// 틀린 칸은 버리고 기본으로 둔다.
pub fn clean(s: &Store, raw: &Value, text: &str) -> Value {
    let fit = match st(&raw["fit"]).trim() {
        "pc" => BUILD,
        "same" => "same",
        "not" => "not",
        _ => "addon",
    };
    let name = Some(line(&raw["name"], 24)).filter(|n| n.chars().count() >= 2).unwrap_or_else(|| head(text, 16));
    let about = line(&raw["about"], 200);
    let said = Some(head(st(&raw["prompt"]).trim(), 3500)).filter(|p| p.chars().count() >= 5);
    let prompt = said.unwrap_or_else(|| if about.is_empty() { format!("{text} 해 줘요") } else { about.clone() });
    let cells = json!({"name": name, "prompt": prompt, "when": raw["when"], "ask": raw["ask"], "links": raw["links"]});
    let spec = desk::shape(&cells, None).map(|(spec, _)| spec).unwrap_or_else(|_| json!({"when": {"at": ["08:00"]}}));
    let mut p = json!({
        "fit": fit, "name": name, "about": about, "prompt": prompt, "when": spec["when"],
        "ask": spec["ask"].as_array().cloned().unwrap_or_default(), "links": spec["ai"]["links"].as_array().cloned().unwrap_or_default(),
        "input": line(&raw["input"], 120), "output": line(&raw["output"], 120), "why": line(&raw["why"], 240), "check": line(&raw["check"], 200),
        "task": head(st(&raw["task"]).trim(), 1500), "not_why": line(&raw["not_why"], 240), "same": "",
    });
    if fit == "same" {
        match book::get(s, st(&raw["same"]).trim()).filter(|a| a.error.is_none()) {
            None => p["fit"] = json!("addon"),
            Some(a) => {
                p["same"] = json!(a.id);
                // 명령이 있는 기능은 앱에서 못 고친다
                if a.commands() {
                    p["fit"] = json!(BUILD);
                    if !truthy(&p["task"]) {
                        p["task"] = json!(format!("이미 있는 '{}'({})를 이 바람대로 고쳐요.", a.name, a.id));
                    }
                }
            }
        }
    }
    if p["fit"] == BUILD && !truthy(&p["task"]) {
        p["task"] = if truthy(&p["about"]) { p["about"].clone() } else { json!(head(text, 300)) };
    }
    p
}

/// 화면에 보일 제안 한 장.
pub fn view(s: &Store, p: &Value) -> Value {
    let (fit, not) = (st(&p["fit"]), p["fit"] == "not");
    let mut conf = json!({"ai": {"links": p["links"]}, "input": p["input"], "output": p["output"]});
    if fit == BUILD {
        conf["fetch"] = json!({"cmd": ["pc"]});
    }
    let face = Addon { id: "_".into(), dir: s.dir.clone(), name: st(&p["name"]).into(), conf, prompt: String::new(), error: None };
    let shape = face.shape();
    let input = if fit == BUILD && !truthy(&p["input"]) { json!("") } else { shape["input"].clone() };
    let missing = |k: &&str| face.links().contains(k) && !book::linked(s, k);
    let needs = LINKS.iter().filter(|(k, _)| missing(k)).map(|(_, name)| format!("{name} 연결")).collect::<Vec<_>>();
    let mut v = json!({
        "name": p["name"], "about": p["about"], "when": if not { json!({}) } else { p["when"].clone() },
        "when_label": if not { String::new() } else { when::label(&p["when"]) },
        "input": if not { json!("") } else { input }, "output": if not { json!("") } else { shape["output"].clone() },
        "perms": if not { json!([]) } else { shape["perms"].clone() }, "ask": p["ask"], "links": p["links"],
        "needs": if not { vec![] } else { needs }, "prompt": if ["addon", "same"].contains(&fit) { p["prompt"].clone() } else { json!("") },
    });
    if truthy(&p["same"]) {
        let id = st(&p["same"]);
        v["same"] = json!({"id": id, "name": book::get(s, id).map_or(id.to_string(), |a| a.name)});
    }
    v
}

/// '이름'을, '이름'은 …
pub fn quoted(name: &str, with: &str, without: &str) -> String {
    format!("'{name}'{}", if jong(name) { with } else { without })
}

impl Plan {
    /// 제안 한 문장과 단추.
    pub fn offer(&self) -> (String, Value) {
        let (p, v) = (&self.plan, &self.view);
        let act = |id: &str, label: &str, to: &str, body: Value| json!({"id": id, "label": label, "call": {"path": format!("/addons/plan/{}/{to}", self.id), "body": body}});
        let go = |label: &str| act("attach", label, "attach", json!({}));
        let drop = act("drop", "그만두기", "drop", json!({}));
        let (text, acts) = match st(&p["fit"]) {
            "same" => (
                format!("이미 있는 {} 하는 일이 같아요. 그 기능을 이 말대로 고칠까요?", quoted(st(&v["same"]["name"]), "과", "와")),
                json!([go("고치기"), act("new", "따로 추가하기", "attach", json!({"as_new": true})), drop]),
            ),
            BUILD => (
                format!("{} {} 에서 명령을 만들어야 해요. plop 이 만들어 추가할까요?", quoted(st(&p["name"]), "은", "는"), pc!("PC")),
                json!([go("만들어 추가하기"), drop]),
            ),
            "not" => (format!("이건 기능으로 추가하기보다 그냥 맡기는 편이 나아 보여요. {}", st(&p["not_why"])), json!([go("그냥 맡기기"), drop])),
            _ => (
                format!("{} 만들어 봤어요. {} {}에 실행돼요. 추가할까요?", quoted(st(&p["name"]), "을", "를"), st(&p["about"]), st(&v["when_label"])),
                json!([go("추가하기"), drop]),
            ),
        };
        (head(&one_line(&text), 300), acts)
    }

    /// 대화에 남길 제안: 한 문장과 받는 것, 내놓는 것, 권한, 더 필요한 것.
    pub fn letter(&self) -> String {
        let (p, v) = (&self.plan, &self.view);
        let mut more = vec![];
        for (name, k) in [("받는 것은", "input"), ("내놓는 것은", "output")] {
            if truthy(&v[k]) {
                more.push(format!("{name} {}", st(&v[k])));
            }
        }
        let list = |v: &Value, k: &str| {
            v.as_array().into_iter().flatten().map(|x| if k.is_empty() { st(x) } else { st(&x[k]) }.to_string()).collect::<Vec<_>>().join(", ")
        };
        if truthy(&v["perms"]) {
            more.push(format!("쓰는 권한은 {}", list(&v["perms"], "label")));
        }
        let mut lines = vec![self.offer().0];
        if !more.is_empty() && ["addon", "same"].contains(&st(&p["fit"])) {
            lines.push(format!("{}예요.", more.join(", ")));
        }
        if truthy(&v["needs"]) {
            lines.push(format!("실행하려면 {}이 필요해요.", list(&v["needs"], "")));
        }
        if truthy(&p["check"]) {
            lines.push(st(&p["check"]).into());
        }
        lines.join("\n")
    }

    /// 스레드의 내 차례 카드.
    pub fn need(&self) -> Value {
        let (text, acts) = self.offer();
        let v = &self.view;
        let perms: Vec<&str> = v["perms"].as_array().into_iter().flatten().map(|x| st(&x["label"])).collect();
        let own = ["addon", "same"].contains(&st(&self.plan["fit"]));
        let note = [st(&v["when_label"]).to_string(), if own { perms.join(", ") } else { String::new() }];
        json!({
            "kind": "addon_plan", "text": text, "sub": if truthy(&v["about"]) { v["about"].clone() } else { json!(text) }, "acts": acts,
            "ref": format!("addon_plan:{}", self.id), "step": "추가할지 고르기", "plan": self.id,
            "note": head(&note.into_iter().filter(|x| !x.is_empty()).collect::<Vec<_>>().join(" · "), 160),
        })
    }

    pub fn public(&self) -> Value {
        let p = &self.plan;
        let mut d = json!({
            "id": self.id, "state": self.state, "text": self.text, "changes": self.changes, "thread": self.thread, "addon": self.addon, "job": self.job,
            "error": self.error, "at": self.at, "updated": self.updated, "src": self.src, "fit": p["fit"], "why": st(&p["why"]), "check": st(&p["check"]),
            "view": self.view, "mac_task": st(&p["task"]), "not_why": st(&p["not_why"]),
        });
        if self.state == "draft" {
            let (say, acts) = self.offer();
            d["say"] = json!(say);
            d["acts"] = acts;
        }
        d
    }
}
