//! Super 에서 묻지 않고 지나가는, 연결된 서비스의 내 자료에만 적기.
//!
//!   캘린더     내 기본 캘린더에 새로 넣는, 아무도 부르지 않는 일정
//!   드라이브   새로 만드는 파일과, 이 일이 만든 파일 고치기
//!   메일       초안, 그리고 내 편지함 안의 정리
//!
//! 누구 것인지 모르면 남과 함께 쓰는 것으로 보고 하던 대로 확인한다.
use super::look::Close;
use super::services::{self, Level};
use super::trial::stranger;
use crate::util::truthy;
use regex::Regex;
use serde_json::Value;
use std::sync::LazyLock;

macro_rules! pat {
    ($name:ident, $re:expr) => {
        static $name: LazyLock<Regex> = LazyLock::new(|| Regex::new($re).unwrap());
    };
}
// 남에게 보이게 하거나 앞으로의 동작을 바꾸는 도구
pat!(
    WIDE,
    r"clear|filter|rule|delegat|permission|access|member|owner|public|acl|setting|vacation|attend|guest|invit|people|collab|editor|comment|watch|hook|subscri|shar"
);
pat!(EVENT, r"event|meeting|appointment|calendar|(?:^|_)quick_?add");
pat!(ADD, r"(?:^|_)(?:create|add|insert|new|quick)(?:_|$)|quickadd");
pat!(FILE, r"^(?:create|new)(?:_(?:[a-z]+_)*(?:file|docs?|document|spreadsheet|sheets?|presentation|slides|folder))?$");
pat!(TIDY, r"draft|label|(?:^|_)(?:un)?(?:star|archive)(?:_|$)|mark_(?:[a-z]+_)*(?:un)?read");
// 칸 이름은 소문자로 붙여 견준다
pat!(TELLS, r"permission|^role$|visibility|notif|^send|anyone|public|share|collab|editor|viewer|writer|reader");
pat!(PLACE, r"parent|folder|drive|destination|^path$|^dir");
pat!(NAMES, r"(?:id|ids|url|urls|uri|link)$|^(?:file|document|doc|spreadsheet|presentation)$");
pat!(WHOSE, r"^calendar|^organi[sz]er|^creator");
pat!(LINKED, r"/d/([\w-]{10,})|[?&]id=([\w-]{10,})");

/// 안쪽까지 모든 칸. 이름은 소문자로 붙여 적는다.
fn cells<'a>(v: &'a Value, name: &str, out: &mut Vec<(String, &'a Value)>) {
    match v {
        Value::Object(m) => m.iter().for_each(|(k, v)| {
            let k: String = k.chars().filter(|c| c.is_alphanumeric()).collect::<String>().to_lowercase();
            out.push((k.clone(), v));
            cells(v, &k, out);
        }),
        Value::Array(a) => a.iter().for_each(|x| {
            if x.is_string() {
                out.push((name.into(), x));
            }
            cells(x, name, out);
        }),
        _ => {}
    }
}

/// 남에게 알리거나 보이게 하는 칸인가. 하지 않는다고 적은 것은 아니다.
fn tells(name: &str, v: &Value) -> bool {
    let off = v.as_str().is_some_and(|s| matches!(s.to_lowercase().as_str(), "none" | "private" | "default" | "false"));
    TELLS.is_match(name) && truthy(v) && !off
}

/// 적어도 나에게만 남는가.
pub fn mine(c: &Close, tool: &str, input: &Value) -> bool {
    let Some((name, Level::Write)) = services::of(tool, input) else { return false };
    let act = services::act(tool);
    let mut all = vec![];
    cells(input, "", &mut all);
    if WIDE.is_match(&act) && !act.contains("draft") || all.iter().any(|(k, v)| tells(k, v)) {
        return false;
    }
    if name == "캘린더" || EVENT.is_match(&act) {
        // 이미 있는 일정은 초대한 사람이 있는지 모른다
        let home = all.iter().filter(|(k, _)| k.starts_with("calendar")).all(|(_, v)| !truthy(v) || *v == "primary");
        let calls = all.iter().any(|(k, v)| !WHOSE.is_match(k) && v.as_str().is_some_and(stranger));
        return ADD.is_match(&act) && home && !calls;
    }
    if name == "메일" {
        return TIDY.is_match(&act) && !all.iter().any(|(_, v)| matches!(v.as_str(), Some("TRASH" | "SPAM")));
    }
    if !private(input) {
        return false;
    }
    let named: Vec<&str> = input
        .as_object()
        .into_iter()
        .flatten()
        .filter(|(k, _)| Some(k.to_lowercase()).is_some_and(|k| NAMES.is_match(&k) && !PLACE.is_match(&k)))
        .filter_map(|(_, v)| v.as_str())
        .filter(|v| !v.is_empty())
        .collect();
    if named.is_empty() {
        return FILE.is_match(&act);
    }
    named.iter().all(|id| made(c, id))
}

/// 이 일이 새로 만든 파일인가. 만든 도구가 돌려준 이름표로만 안다. 그 뒤에 남에게 열어 주었으면 아니다.
fn made(c: &Close, id: &str) -> bool {
    let id = LINKED.captures(id).and_then(|m| m.get(1).or(m.get(2))).map_or(id, |m| m.as_str());
    let Some(job) = c.job.filter(|_| id.len() >= 10 && id.chars().all(|c| c.is_ascii_alphanumeric() || "-_".contains(c))) else { return false };
    let told = format!(
        r#"(?:^|[^A-Za-z_])(?:(?:file|document|doc|spreadsheet|presentation)_?)?(?:id|Id|ID)[\\"']*\s*[:=]\s*[\\"']*{id}(?:[^\w-]|$)|/d/{id}(?:[^\w-]|$)"#
    );
    let Ok(told) = Regex::new(&told) else { return false };
    let rows =
        c.store.q("SELECT tool, input, result FROM tool_calls WHERE job_id=? AND IFNULL(ok,1)=1 AND tool LIKE 'mcp\\_\\_%' ESCAPE '\\' ORDER BY id", [job]);
    let mut mine = false;
    for r in &rows {
        let Some(("드라이브", level)) = services::of(r.s("tool"), &Value::Null) else { continue };
        let (act, input) = (services::act(r.s("tool")), r.s("input"));
        // 긴 입력은 잘려서, 어떤 입력은 한 칸만 남는다. 다 보이지 않으면 모르는 것이다
        let whole = serde_json::from_str::<Value>(input).ok().filter(Value::is_object);
        if matches!(level, Level::Out | Level::Remove) || WIDE.is_match(&act) {
            if whole.is_none() || input.contains(id) {
                return false;
            }
        } else if level == Level::Write && FILE.is_match(&act) {
            mine |= told.is_match(r.s("result")) && whole.is_some_and(|v| private(&v));
        }
    }
    mine
}

/// 남의 자리나 남에게 보이는 자리에 만들지 않았나.
fn private(input: &Value) -> bool {
    let mut all = vec![];
    cells(input, "", &mut all);
    !all.iter().any(|(k, v)| tells(k, v) || truthy(v) && PLACE.is_match(k) && *v != "root")
}
