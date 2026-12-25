//! 설정(config.json)에서 새 plop 이 읽는 칸만 옮긴다. 비밀로 보이는 값은 두고 오고, 결과와 첨부는 제자리에서 보게 작업 폴더를 그대로 잇는다.
use super::old::Old;
use crate::permissions::kinds::Mode;
use crate::prelude::*;
use crate::{backup, paths, toolkit};
use std::collections::HashSet;
use std::path::{Path, PathBuf};

const KEEP: &str = "owner work_dir workshop drafts trash guide_file cats default_cat local_only_cats blocked_dirs deny_commands engines roles route \
    parallel parallel_save_at ram_gate ram_need_gb ram_check_sec ram_max_wait_min context_slim ext_box baton baton_split baton_split_after lean_prompt \
    quick permissions perm_level perm_threads perm_projects perm_engines perm_review perm_outside super_mode lifeline_guard ask_wait_min ask_wait_outside_min status_file \
    feedback_file feedback_mode report_level next_actions talk_front talk_offer talk_draw richtalk talk_parallel talk_effort talk_first_wait talk_trace timeouts idle_min services \
    live_services live_words controls notify presence prefs lang view awake daily backup gitpr sessions me memory suggest signals detect addonplan link \
    brain connectors extend agents find links flow access job_kit job_sandbox many projects proxy sian seek evolve launchd_label";
/// 문 번호와 사본 표시는 옛 plop 의 것이다
const NOT_LINK: [&str; 2] = ["lan_port", "allow_copy"];
/// 키의 값이 아니라 이름을 적는 칸
const NAMES_A_KEY: [&str; 5] = ["key", "key_env", "key_file", "use_api_key", "youtube_key"];
/// 새 plop 이 아는 메신저 통로(channels)와, 옛 plop 만 읽던 키의 자리
const BOTS: [&str; 3] = ["telegram", "slack", "webhook"];
const NOT_BOT: [&str; 3] = ["token_env", "key_env", "key_file"];
const KINDS: [&str; 4] = ["claude_code", "agy", "codex", "openai"];
/// server/config.py 의 기본값. 새 plop 의 기본값과 달라 적어 두지 않으면 결과를 엉뚱한 곳에서 찾는다
const OLD_SHOP: &str = "_AI작업실";
/// 결과가 제자리에 있는지 볼 만큼. 구름 드라이브에 둔 폴더면 하나하나가 느리다
const LOOKED: usize = 400;

#[derive(Default)]
pub struct Settings {
    pub patch: Map<String, Value>,
    /// 두고 온 칸의 이름
    pub left: Vec<String>,
    /// 비밀로 보여 옮기지 않은 자리
    pub secrets: Vec<String>,
    /// 키를 다시 넣어야 쓰는 AI
    pub keyed: Vec<String>,
    /// 꺼 둔 채로 옮긴 메신저 통로
    pub bots: Vec<String>,
    pub broken: bool,
}

/// 결과를 둔 작업 폴더.
#[derive(Default)]
pub struct Work {
    pub dir: Option<PathBuf>,
    pub there: usize,
    pub gone: usize,
}

pub fn read(dir: &Path) -> Settings {
    let mut out = Settings::default();
    let text = std::fs::read_to_string(dir.join("config.json")).ok();
    let user = text.map(|t| parse(t.trim_start_matches('\u{feff}')));
    out.broken = user.as_ref().is_some_and(|u| !u.is_object());
    let user = user.and_then(|u| u.as_object().cloned()).unwrap_or_default();
    for (k, v) in user {
        if k == "channels" {
            out.channels(v);
        } else if !KEEP.split_whitespace().any(|x| x == k) {
            out.left.push(k);
        } else if let Some(v) = out.clean(&k, &k, v) {
            out.patch.insert(k, v);
        }
    }
    if let Some(link) = out.patch.get_mut("link").and_then(Value::as_object_mut) {
        NOT_LINK.iter().for_each(|k| drop(link.shift_remove(*k)));
    }
    out.front(dir);
    out.engines(added(dir));
    out.patch.entry("workshop").or_insert(json!(OLD_SHOP));
    out
}

impl Settings {
    /// 비밀로 보이는 값을 뺀다.
    fn clean(&mut self, at: &str, key: &str, v: Value) -> Option<Value> {
        // "비밀 파일 읽기"의 방식처럼 이름만 비밀 같은 칸
        let mode = at.starts_with("permissions.") && Mode::from(st(&v)).is_some();
        let named = backup::secret_name(key) && !NAMES_A_KEY.contains(&key) && !mode;
        match v {
            Value::Object(m) => Some(m.into_iter().filter_map(|(k, v)| Some((k.clone(), self.clean(&format!("{at}.{k}"), &k, v)?))).collect()),
            Value::Array(a) => Some(a.into_iter().filter_map(|v| self.clean(at, key, v)).collect()),
            Value::String(s) if !s.is_empty() && (named || backup::secret_text(&s)) => {
                self.secrets.push(at.into());
                None
            }
            Value::Number(_) if named => None,
            v => Some(v),
        }
    }

    /// 메신저 통로. 봇에게 온 말은 한 번만 읽을 수 있어 두 plop 이 나눠 갖게 되므로 꺼 둔다.
    fn channels(&mut self, all: Value) {
        let mut kept = Map::new();
        for (name, v) in all.as_object().into_iter().flatten() {
            let Some(mut one) = Some(v).filter(|v| BOTS.contains(&st(&v["type"]))).and_then(|v| self.clean(&format!("channels.{name}"), name, v.clone()))
            else {
                self.left.push(format!("channels.{name}"));
                continue;
            };
            if !truthy(&one["off"]) {
                self.bots.push(name.clone());
            }
            NOT_BOT.iter().filter_map(|k| one.as_object_mut()?.shift_remove(*k)).for_each(drop);
            one["off"] = json!(true);
            kept.insert(name.clone(), one);
        }
        if !kept.is_empty() {
            self.patch.insert("channels".into(), Value::Object(kept));
        }
    }

    /// 제 도메인으로 여는 길(front). 옛 plop 은 열어 둔 이름을 따로 적어 두었다. 주인을 적지 않았으면 새 plop 에서는 닫힌다.
    fn front(&mut self, dir: &Path) {
        let Some(old) = self.patch.shift_remove("access") else { return };
        let names = std::fs::read_to_string(dir.join("hosts.txt")).unwrap_or_default();
        let hosts: Vec<&str> = names.lines().map(str::trim).filter(|l| !l.is_empty() && !l.starts_with('#')).collect();
        if hosts.is_empty() || !truthy(&old["team"]) || !truthy(&old["owners"]) {
            return self.left.push("access".into());
        }
        self.patch.insert("access".into(), json!({"hosts": hosts, "team": old["team"], "owners": old["owners"], "aud": old["aud"]}));
    }

    /// 새 plop 이 아는 AI 만. 키로 쓰던 것은 키를 다시 넣어야 한다. added 는 설정 밖에 적혀 있던 것.
    fn engines(&mut self, added: Map<String, Value>) {
        if self.patch.get("engines").is_none_or(|e| !e.is_object()) {
            self.patch.insert("engines".into(), json!({}));
        }
        let Some(all) = self.patch.get_mut("engines").and_then(Value::as_object_mut) else { return };
        for (name, one) in added {
            all.entry(name).or_insert(one);
        }
        let known = |c: &Value| c["type"].is_null() || KINDS.contains(&st(&c["type"]));
        for name in all.iter().filter(|(_, c)| !known(c)).map(|(n, _)| n.clone()).collect::<Vec<_>>() {
            all.shift_remove(&name);
            self.left.push(format!("engines.{name}"));
        }
        if all.is_empty() {
            self.patch.shift_remove("engines");
            return;
        }
        self.keyed = all.iter().filter(|(_, c)| ["key", "key_file", "profile"].iter().any(|k| truthy(&c[*k]))).map(|(n, _)| n.clone()).collect();
    }

    /// 서버마다 어떤 일에 붙일지. 사람이 적어 둔 것이 있으면 그것을 둔다.
    pub fn rules(&mut self, all: Map<String, Value>) {
        if all.is_empty() {
            return;
        }
        let kit = self.patch.entry("job_kit").or_insert(json!({}));
        for (name, rule) in all.into_iter().filter(|_| kit.is_object()).collect::<Vec<_>>() {
            if kit["rules"][&name].is_null() {
                kit["rules"][name] = rule;
            }
        }
    }

    /// 작업 폴더를 정한다. asked 는 사람이 알려 준 곳.
    pub fn work(&mut self, old: &Old, asked: Option<&str>) -> Result<Work, String> {
        let results = results(old);
        let there = |d: &PathBuf| results.iter().filter(|p| d.join(p).exists()).count();
        let dir = match (asked.map(str::trim).filter(|s| !s.is_empty()), self.patch.get("work_dir").map(st).filter(|s| !s.is_empty())) {
            (Some(a), _) if paths::away(a) || !conf::expand(a).is_dir() => return Err("알려 준 작업 폴더가 없어요. 자리를 확인해 주세요.".into()),
            (Some(a), _) => Some(conf::expand(a)),
            (None, Some(w)) => Some(conf::expand(w)),
            (None, None) => guess(&old.dir, st(&self.patch["workshop"]), &there),
        };
        let Some(dir) = dir else { return Ok(Work { gone: results.len(), ..Work::default() }) };
        self.patch.insert("work_dir".into(), json!(dir.to_string_lossy()));
        let tools = old.dir.parent().map(toolkit::prints).filter(|t| t.as_object().is_some_and(|t| !t.is_empty()));
        self.patch.extend(tools.map(|t| (toolkit::OLD.to_string(), t)));
        let there = there(&dir);
        Ok(Work { there, gone: results.len() - there, dir: Some(dir) })
    }
}

/// 확장 화면에서 더한 AI. 하나가 파일 하나다(server/extend.py 의 _engine_defs).
fn added(dir: &Path) -> Map<String, Value> {
    let one = |e: std::fs::DirEntry| {
        let name = e.file_name().to_str()?.strip_suffix(".json")?.to_string();
        let v = std::fs::read_to_string(e.path()).ok().map(|s| parse(&s)).filter(Value::is_object)?;
        Some((name, v))
    };
    std::fs::read_dir(dir.join("engines")).into_iter().flatten().flatten().filter_map(one).collect()
}

/// 적어 두지 않은 작업 폴더: 옛 plop 의 폴더 세 칸 위(그 판의 기본값)나 ~/plop. 결과가 더 많이 있는 쪽이다.
fn guess(data: &Path, shop: &str, there: &dyn Fn(&PathBuf) -> usize) -> Option<PathBuf> {
    let up = data.ancestors().nth(4).map(PathBuf::from);
    [Some(conf::home().join("plop")), up].into_iter().flatten().filter(|d| d.join(shop).is_dir()).max_by_key(|d| there(d))
}

/// 새것부터 LOOKED 개까지의 결과 파일(작업 폴더에서 본 자리).
fn results(old: &Old) -> Vec<String> {
    let mut all = vec![];
    let _ = old.rows("jobs", |r| {
        all.extend(r.os("path").map(|p| p.lines().next().unwrap_or("").trim().to_string()).filter(|p| !p.is_empty() && !paths::away(p)));
        Ok(())
    });
    let mut seen = HashSet::new();
    all.into_iter().rev().filter(|p| seen.insert(p.clone())).take(LOOKED).collect()
}

/// 옮긴 설정을 적는다. 앞서 가져온 뒤에 여기서 바꾼 칸은 두고 그 이름을 준다. was 는 앞서 적은 것.
pub fn save(patch: Map<String, Value>, was: &Value) -> Vec<String> {
    let (here, new): (Vec<_>, Vec<_>) = patch.into_iter().partition(|(k, v)| {
        let changed = |cur: Value| cur != was[k] && cur != *v;
        !was.is_null() && conf::given(k).is_some_and(changed)
    });
    let mut left: Vec<String> = here.into_iter().map(|(k, _)| k).collect();
    let new: Map<String, Value> = new.into_iter().collect();
    if conf::save(Value::Object(new.clone())).is_err() {
        // 틀린 칸 하나 때문에 모두 잃지 않게 하나씩
        left.extend(new.into_iter().filter(|(k, v)| conf::save(json!({k: v})).is_err()).map(|(k, _)| k));
    }
    left
}
