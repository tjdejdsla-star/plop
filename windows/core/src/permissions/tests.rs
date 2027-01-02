//! 명령 한 줄 → 종류와 방식. 표가 길수록 좋다: 빠져나가는 길을 찾으면 여기에 한 줄 더한다.
use super::classify::classify;
use super::command::Desk;
use super::kinds::{Found, Kind, Mode};
use super::levels::{Level, Policy};
use super::place::{Ground, Spot, Style};
use serde_json::{json, Value};
use std::collections::HashMap;

mod asking;
#[cfg(unix)]
mod eyes;
mod look;
#[cfg(target_os = "macos")]
mod mac;
#[cfg(unix)]
mod outbox;
mod powershell;
#[cfg(unix)]
mod records;
mod slips;
#[cfg(unix)]
mod trial;
mod unix;
mod windows;

fn no_procs() -> Vec<crate::os::Process> {
    let one = |pid, parent, name: &str| crate::os::Process { pid, parent, name: name.into() };
    let me = std::process::id();
    vec![one(4000, me, "claude.exe"), one(4100, me, "node.exe"), one(4200, 1, "notepad.exe"), one(me, 1, "plop.exe")]
}

/// 윈도우 PC 한 대: 사용자 user, 작업 폴더 D:\Work, 작업실 D:\Work\작업실.
pub fn windows() -> Ground {
    let mut env = HashMap::new();
    for (k, v) in [
        ("USERPROFILE", r"C:\Users\user"),
        ("APPDATA", r"C:\Users\user\AppData\Roaming"),
        ("LOCALAPPDATA", r"C:\Users\user\AppData\Local"),
        ("TEMP", r"C:\Users\user\AppData\Local\Temp"),
        ("SYSTEMROOT", r"C:\Windows"),
        ("WINDIR", r"C:\Windows"),
        ("PROGRAMFILES", r"C:\Program Files"),
        ("COMSPEC", r"C:\Windows\system32\cmd.exe"),
        ("HOMEDRIVE", "C:"),
        ("HOMEPATH", r"\Users\user"),
        ("PUBLIC", r"C:\Users\Public"),
    ] {
        env.insert(k.to_string(), v.to_string());
    }
    fill(
        Style::Windows,
        env,
        [r"C:\Users\user", r"D:\Work", r"D:\Work\작업실"],
        &[r"C:\Users\user\AppData\Roaming\plop", r"C:\Users\user\AppData\Local\Programs\plop"],
        r"D:\Server",
    )
}

/// 리눅스와 맥처럼 / 로 적는 곳(파이썬 판의 시험 자료를 그대로 쓴다).
pub fn unix() -> Ground {
    let env = [("HOME".to_string(), "/Users/me".to_string())].into_iter().collect();
    fill(Style::Unix, env, ["/Users/me", "/Users/me/Work", "/Users/me/Work/_AI작업실"], &["/Users/me/Work/_AI작업실/projects/plop/data"], "/Users/me/.hub")
}

fn fill(style: Style, env: HashMap<String, String>, [home, work, shop]: [&str; 3], data: &[&str], blocked: &str) -> Ground {
    let blank = Spot { show: String::new(), key: String::new() };
    let mut g = Ground {
        style,
        home: blank.clone(),
        work: blank.clone(),
        shop: blank,
        data: vec![],
        code: vec![],
        lent: vec![],
        open: vec![],
        blocked: vec![blocked.into()],
        hosts: vec!["127.0.0.1:8787".into(), "localhost:8787".into(), "0.0.0.0:8787".into()],
        env,
        guard: true,
        disk: false,
        procs: no_procs,
    };
    let at = |g: &Ground, p: &str| g.spot(None, p).expect("시험 자리");
    g.home = at(&g, home);
    g.work = at(&g, work);
    g.shop = at(&g, shop);
    g.data = data.iter().map(|d| at(&g, d)).collect();
    g.lent = data.iter().map(|d| at(&g, &format!("{d}/bundle"))).collect();
    g.open = vec![at(&g, &format!("{work}/web-apps"))];
    g
}

fn found(g: &Ground, level: Level, tool: &str, input: &Value) -> (Mode, Found) {
    let policy = Policy::new(&json!({}), level);
    let mode = |k: Kind| policy.mode(k);
    let f = classify(&Desk { g, cwd: &g.work, mode: &mode, close: None }, tool, input);
    (policy.mode(f.kind), f)
}

/// 기본 단계(Basic)에서 명령 한 줄의 종류.
fn kind(g: &Ground, tool: &str, cmd: &str) -> Kind {
    found(g, Level::Basic, tool, &json!({"command": cmd})).1.kind
}

/// 표를 돌려 틀린 줄을 한꺼번에 보여 준다.
fn table(g: &Ground, tool: &str, rows: &[(&str, Kind)]) {
    let bad: Vec<String> = rows
        .iter()
        .filter_map(|(cmd, want)| {
            let got = kind(g, tool, cmd);
            (got != *want).then(|| format!("{tool}: {cmd}\n    바라는 것 {want:?}, 나온 것 {got:?}"))
        })
        .collect();
    assert!(bad.is_empty(), "\n{} / {} 줄이 달라요\n{}", bad.len(), rows.len(), bad.join("\n"));
}

/// 묻지 않고 지나가거나, 한 번 허용한 것에 묻어서 지나가면 안 되는 명령들.
fn never_free(g: &Ground, tool: &str, rows: &[&str]) {
    let bad: Vec<String> = rows
        .iter()
        .filter_map(|cmd| {
            let (m, f) = found(g, Level::Basic, tool, &json!({"command": cmd}));
            (m == Mode::Allow || m == Mode::Remember && !f.sigs.is_empty()).then(|| format!("{tool}: {cmd}\n    나온 것 {:?} {m:?}", f.kind))
        })
        .collect();
    assert!(bad.is_empty(), "\n{} / {} 줄이 그냥 지나가요\n{}", bad.len(), rows.len(), bad.join("\n"));
}

/// 읽기만 하거나 작업실 안의 일이라 묻지 않고 지나가야 하는 명령들.
fn free(g: &Ground, tool: &str, rows: &[&str]) {
    let bad: Vec<String> = rows
        .iter()
        .filter_map(|cmd| {
            let (m, f) = found(g, Level::Basic, tool, &json!({"command": cmd}));
            (m != Mode::Allow).then(|| format!("{tool}: {cmd}\n    나온 것 {:?} {m:?} {:?}", f.kind, f.sigs))
        })
        .collect();
    assert!(bad.is_empty(), "\n{} / {} 줄을 쓸데없이 물어요\n{}", bad.len(), rows.len(), bad.join("\n"));
}

#[test]
fn a_talk_opens_other_folders_only_when_reading_outside_is_allowed() {
    crate::temp::data("open-dirs");
    let [mine, unasked] = ["open", "unasked"].map(crate::temp::folder);
    std::fs::write(unasked.join(crate::os::ASKS), "").unwrap();
    let dirs = json!([mine, unasked, mine.join("없는 폴더"), "~", "상대 길"]);
    let guide = crate::prompts::guide();
    for (level, want) in [("basic", vec![guide.clone()]), ("auto", vec![mine, guide])] {
        crate::conf::save(json!({"perm_level": level, "talk_read_dirs": dirs})).unwrap();
        assert_eq!(super::open_dirs(), want, "{level}");
    }
}
