//! 기능 하나 = 자료 폴더의 addons/<이름>/. addon.json 에 이름과 때와 명령을, prompt.md 에 AI 에게 줄 지시를 둔다.
use super::{keys, when, Live};
use crate::app::VERSION;
use crate::prelude::*;
use std::path::{Path, PathBuf};

/// 명령 없는 기능이 읽을 수 있는 곳
pub const LINKS: [(&str, &str); 5] = [("calendar", "캘린더"), ("mail", "메일"), ("drive", "드라이브"), ("linear", "Linear"), ("jira", "Jira")];

/// 지금 읽을 수 있게 이어져 있나.
pub fn linked(s: &Store, kind: &str) -> bool {
    !crate::connectors::holders(s, kind).is_empty()
}

/// 이을 수 있는 곳마다 지금 이어져 있는지 한 줄로. 기능을 짜는 AI 에게 준다.
pub fn links_now(s: &Store) -> String {
    let word = |k: &str| if linked(s, k) { "연결됨" } else { "연결 안 됨" };
    LINKS.map(|(k, name)| format!("{k}({name}, {})", word(k))).join(", ")
}

/// 쓰는 권한: (이름, 화면의 말, 권한 단계의 몇째인가)
const PERMS: [(&str, &str, usize); 13] = [
    ("files.read", pc!("PC 파일 읽기"), 0),
    ("files.write", pc!("PC 파일 만들고 고치기"), 1),
    ("run", pc!("PC 에서 명령 실행하기"), 2),
    ("net", "인터넷 쓰기", 0),
    ("calendar.read", "캘린더 읽기", 0),
    ("mail.read", "메일 읽기", 0),
    ("drive.read", "드라이브 읽기", 0),
    ("linear.read", "Linear 읽기", 0),
    ("jira.read", "Jira 읽기", 0),
    ("calendar.write", "캘린더에 넣기", 1),
    ("send", "외부 전송(메신저·메일)", 2),
    ("github", "GitHub 저장소 만들기·올리기", 2),
    ("plop.say", "plop 에 알리기", 0),
];
const NEEDS: [(&str, &str); 3] = [("read", "읽기만"), ("write", "만들고 고치기"), ("run", "명령 실행하기")];
/// 켜고 끈 것 {이름: 켬}. addon.json 의 on 보다 먼저다
const ON: &str = "addons_on";
/// 말로 만든 기능의 지시 끝에 붙는 답하는 법. AI 에게만 필요해 화면에는 떼고 보인다
const TAIL: &str =
    "\n\n결과는 JSON 객체 {\"say\": \"알릴 말\"} 하나로 내요. 알릴 말은 해요체 몇 문장, 마크다운 기호 없이. 알릴 것이 없으면 say 를 빈 글로 둬요(그러면 알리지 않아요).";

pub struct Addon {
    pub id: String,
    pub dir: PathBuf,
    pub name: String,
    /// addon.json 그대로
    pub conf: Value,
    pub prompt: String,
    /// 쓸 수 없는 까닭
    pub error: Option<String>,
}

/// 지시 끝에 답하는 법을 붙인다. 이미 있으면 그대로다.
pub fn tailed(task: &str) -> String {
    let task = task.trim_end();
    format!("{}{TAIL}", task.strip_suffix(TAIL).unwrap_or(task))
}

pub fn root(s: &Store) -> PathBuf {
    s.dir.join("addons")
}

pub fn fits_id(id: &str) -> bool {
    let ok = |c: char| c.is_ascii_alphanumeric() || c == '-' || c == '_';
    (1..=41).contains(&id.len()) && id.chars().all(ok) && id.starts_with(|c: char| c.is_ascii_alphanumeric())
}

/// 붙어 있는 기능 모두. 설정이 깨진 것도 까닭과 함께 둔다.
pub fn load(s: &Store) -> Vec<Addon> {
    let dirs = std::fs::read_dir(root(s)).into_iter().flatten().flatten();
    let mut ids: Vec<String> = dirs.filter_map(|d| d.file_name().into_string().ok()).collect();
    ids.sort();
    ids.iter().filter_map(|id| get(s, id)).collect()
}

pub fn get(s: &Store, id: &str) -> Option<Addon> {
    let dir = fits_id(id).then(|| root(s).join(id))?;
    let raw = std::fs::read_to_string(dir.join("addon.json")).ok()?;
    let mut a = Addon { id: id.into(), prompt: String::new(), name: id.into(), conf: json!({}), error: None, dir };
    match serde_json::from_str::<Value>(raw.trim_start_matches('\u{feff}')) {
        Ok(conf) if conf.is_object() => {
            let name = head(&one_line(st(&conf["name"])), 40);
            a.name = if name.is_empty() { id.into() } else { name };
            a.prompt = std::fs::read_to_string(a.dir.join("prompt.md")).unwrap_or_else(|_| st(&conf["prompt"]).into());
            a.error = misfit(st(&conf["plop"]), VERSION);
            a.conf = conf;
        }
        Ok(_) => a.error = Some("설정을 읽지 못했어요: addon.json 이 객체가 아니에요".into()),
        Err(e) => a.error = Some(format!("설정을 읽지 못했어요: {}", head(&e.to_string(), 120))),
    }
    Some(a)
}

/// 이 plop 에서 못 쓰는 기능이면 그 까닭. want 는 ">=1.17,<2" 꼴.
fn misfit(want: &str, have: &str) -> Option<String> {
    let read = |v: &str| -> Option<[u32; 3]> {
        let mut out = [0; 3];
        let parts: Vec<&str> = v.split('.').collect();
        for (i, p) in parts.iter().enumerate() {
            *out.get_mut(i)? = p.parse().ok()?;
        }
        Some(out)
    };
    let have_v = read(have)?;
    for part in want.split(',').map(str::trim).filter(|p| !p.is_empty()) {
        let at = part.find(|c: char| c.is_ascii_digit()).unwrap_or(part.len());
        let (op, v) = (part[..at].trim(), read(&part[at..]));
        let ok = match (op, v) {
            (">=" | "", Some(v)) => have_v >= v,
            ("<=", Some(v)) => have_v <= v,
            (">", Some(v)) => have_v > v,
            ("<", Some(v)) => have_v < v,
            ("==" | "=", Some(v)) => have_v == v,
            _ => return Some(format!("plop 판 적는 법이 틀렸어요: {} (예: >=1.17)", head(want, 40))),
        };
        if !ok {
            return Some(format!("이 기능은 plop {want} 에서 작동해요(지금 {have})."));
        }
    }
    None
}

impl Addon {
    /// 스스로 돌지 않고 일하는 AI 가 꺼내 쓰는 것인가.
    pub fn tool(&self) -> bool {
        self.conf["kind"] == "tool"
    }

    /// 지시에서 사람이 읽고 고치는 곳과, 답하는 법이 붙어 있었나.
    pub fn task(&self) -> (&str, bool) {
        let whole = self.prompt.trim_end();
        whole.strip_suffix(TAIL).map_or((whole, false), |task| (task, true))
    }

    /// 사람이나 AI 가 고친 지시. 떼고 보여 준 답하는 법을 도로 붙인다.
    pub fn retask(&self, task: &str) -> String {
        if self.task().1 {
            tailed(task)
        } else {
            task.into()
        }
    }

    pub fn fetches(&self) -> bool {
        truthy(&self.conf["fetch"])
    }

    /// 명령을 돌리는 기능인가. 앱에서는 켜고 끄기만 된다.
    pub fn commands(&self) -> bool {
        self.fetches() || truthy(&self.conf["apply"]) || self.tool() || self.hook_runs()
    }

    pub fn links(&self) -> Vec<&'static str> {
        let has = |k: &str| self.conf["ai"]["links"].as_array().is_some_and(|l| l.iter().any(|x| x == k));
        LINKS.iter().map(|(k, _)| *k).filter(|k| has(k)).collect()
    }

    /// 부르는 말. 작성칸에 더해 둔 단추의 말도 부르는 말이다.
    pub fn asks(&self) -> Vec<String> {
        let own = self.conf["ask"].as_array().into_iter().flatten().map(|v| st(v).to_string()).filter(|v| !v.is_empty()).take(6);
        let mut out: Vec<String> = own.chain(self.says().iter().map(|c| st(&c["say"]).to_string())).collect();
        let mut seen = std::collections::HashSet::new();
        out.retain(|w| seen.insert(w.clone()));
        out
    }

    /// 작성칸에 더하는 단추 [{say, button}].
    pub fn says(&self) -> Vec<Value> {
        let one = |c: &Value| {
            let (say, button) = (head(&one_line(st(&c["say"])), 40), head(&one_line(st(&c["button"])), 20));
            let button = if button.is_empty() { head(&say, 20) } else { button };
            (!say.is_empty()).then(|| json!({"say": say, "button": button}))
        };
        self.conf["commands"].as_array().into_iter().flatten().filter_map(one).take(6).collect()
    }

    /// 알릴 때 쓰는 이름.
    pub fn label(&self) -> &str {
        Some(st(&self.conf["say"]["label"])).filter(|l| !l.is_empty()).unwrap_or(&self.name)
    }

    pub fn on(&self, s: &Store) -> bool {
        self.error.is_none() && s.get(ON)[&self.id].as_bool().unwrap_or(self.conf["on"] != json!(false))
    }

    /// 쓰는 권한. 적혀 있지 않으면 설정에서 짐작한다.
    fn perms(&self) -> Vec<usize> {
        let at = |id: &str| PERMS.iter().position(|p| p.0 == id);
        if let Some(said) = self.conf["perms"].as_array().filter(|l| !l.is_empty()) {
            return said.iter().filter_map(|p| at(st(p))).collect();
        }
        let mut ids: Vec<String> = if self.fetches() || truthy(&self.conf["apply"]) || self.hook_runs() { vec!["run".into()] } else { vec![] };
        ids.extend(self.links().iter().map(|k| format!("{k}.read")));
        if !self.tool() {
            ids.push("plop.say".into());
        }
        ids.iter().filter_map(|id| at(id)).collect()
    }

    /// 바라는 크기: 읽기만, 만들고 고치기, 명령 돌리기. 적어 둔 것이 쓰는 권한보다 낮을 수 없다.
    fn needs(&self, perms: &[usize]) -> usize {
        let said = NEEDS.iter().position(|(id, _)| self.conf["needs"] == *id).unwrap_or(0);
        perms.iter().map(|p| PERMS[*p].2).fold(said, usize::max)
    }

    /// 받아 붙인 코드가 이 PC 에서 명령을 돌리나. 처음 켤 때 한 번 알린다.
    pub fn outside(&self) -> bool {
        self.commands() || self.needs(&self.perms()) == 2
    }

    /// 받는 것, 내놓는 것, 쓰는 권한.
    pub fn shape(&self) -> Value {
        let perms = self.perms();
        let said = |k: &str| head(st(&self.conf[k]), 200);
        let names: Vec<&str> = LINKS.iter().filter(|(k, _)| self.links().contains(k)).map(|(_, name)| *name).collect();
        let input = match said("input") {
            t if !t.is_empty() || self.tool() => t,
            _ if self.fetches() => "가져오기 명령이 주는 새 자료".into(),
            _ if names.is_empty() => "정한 때".into(),
            _ => format!("{}에서 읽은 것", names.join("·")),
        };
        let output = match said("output") {
            t if t.is_empty() && !self.tool() => "plop 알림 카드".into(),
            t => t,
        };
        let need = NEEDS[self.needs(&perms)];
        json!({
            "input": input, "output": output, "perms": perms.iter().map(|p| json!({"id": PERMS[*p].0, "label": PERMS[*p].1})).collect::<Vec<_>>(),
            "needs": {"id": need.0, "label": need.1}, "plop": head(st(&self.conf["plop"]), 40),
        })
    }

    /// 언제 도는지 한 줄. 부르는 말만 있으면 그 말.
    fn when_label(&self) -> String {
        if self.tool() {
            return String::new();
        }
        if truthy(&self.conf["when"]) {
            return when::label(&self.conf["when"]);
        }
        self.asks().first().map_or_else(|| self.hook_label(), |a| format!("\"{a}\" 라고 하면"))
    }

    /// 글 안의 {dir} 을 이 기능의 폴더로.
    pub fn fill(&self, text: &str) -> String {
        text.replace("{dir}", &self.dir.to_string_lossy())
    }

    /// 화면에 줄 모양. 명령은 보이지 않는다.
    pub fn public(&self, app: &A) -> Value {
        let (s, c) = (&app.store, &self.conf);
        let last = s.get(&last_key(&self.id));
        let made = [("app", "앱에서 추가함"), ("plop", "plop 이 추가함")].into_iter().find(|(k, _)| c["made"] == *k).unwrap_or(("me", "내가 추가함"));
        let hidden = truthy(&c["fetch"]) || truthy(&c["apply"]);
        let mut d = json!({
            "id": self.id, "name": self.name, "on": self.on(s), "busy": app.of::<Live>().busy.lock().contains(&self.id),
            "when": if c["when"].is_object() { c["when"].clone() } else { json!({}) }, "ask": self.asks(), "error": self.error,
            "last": if last.is_object() { json!({"at": last["at"], "ok": last["ok"], "note": last["note"], "did": last["did"]}) } else { Value::Null },
            "editable": !self.commands() && self.error.is_none(), "prompt": if hidden { String::new() } else { head(self.task().0, 4000) },
            "links": self.links(), "about": head(st(&c["about"]), 200), "label": st(&c["say"]["label"]),
            "kind": if self.tool() { "tool" } else { "agent" }, "made": made.0, "made_label": made.1, "builtin": false, "removable": true,
            "job": c["job"], "outside": self.outside(), "when_label": self.when_label(),
            "use": if self.tool() { head(&self.fill(st(&c["use"]["when"])), 200) } else { String::new() }, "palette": keys::of(self),
        });
        if let (Some(d), Value::Object(shape)) = (d.as_object_mut(), self.shape()) {
            d.extend(shape);
        }
        d
    }
}

pub fn last_key(id: &str) -> String {
    format!("addon_last:{id}")
}

pub fn set_on(s: &Store, id: &str, on: Option<bool>) {
    let mut all = s.get(ON).as_object().cloned().unwrap_or_default();
    match on {
        Some(on) => all.insert(id.into(), json!(on)),
        None => all.remove(id),
    };
    s.set(ON, Value::Object(all));
}

/// 사람이 켜고 끈 적이 있으면 그 값.
pub fn chosen(s: &Store, id: &str) -> Value {
    s.get(ON)[id].clone()
}

/// 켜 둔 기능들이 작성칸에 더하는 단추.
pub fn commands(s: &Store) -> Vec<Value> {
    let on = load(s).into_iter().filter(|a| a.on(s));
    let of = |a: Addon| a.says().into_iter().take(4).map(move |c| json!({"addon": a.id, "say": c["say"], "button": c["button"]})).collect::<Vec<_>>();
    on.flat_map(of).take(12).collect()
}

/// 화면에 줄 기능 모두.
pub fn shown(app: &A) -> Value {
    load(&app.store).iter().map(|a| a.public(app)).collect()
}

pub fn write(dir: &Path, conf: &Value, prompt: Option<&str>) -> std::io::Result<()> {
    if let Some(p) = prompt {
        write_file(&dir.join("prompt.md"), format!("{}\n", p.trim_end()).as_bytes())?;
    }
    write_file(&dir.join("addon.json"), &serde_json::to_vec_pretty(conf)?)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn an_addon_says_which_plop_it_fits() {
        assert_eq!((misfit("", "1.18.0"), misfit(">=1.17", "1.18.0"), misfit(">=1.17,<2", "1.18.0")), (None, None, None));
        assert!(misfit(">=1.19", "1.18.0").is_some_and(|w| w.contains("1.19")) && misfit("<1.18", "1.18.0").is_some());
        assert!(misfit("새것", "1.18.0").is_some_and(|w| w.contains("적는 법")));
    }

    #[test]
    fn only_plain_names_are_addons() {
        assert!(fits_id("meet-2") && fits_id("u19ab_x"));
        assert!(!fits_id("") && !fits_id(".trash") && !fits_id("../x") && !fits_id("a/b") && !fits_id("회의") && !fits_id(&"a".repeat(42)));
    }
}
