//! opus 같은 별칭이 지금 가리키는 판(server/detect.py 의 claude_versions). Claude Code 에 고를 수 있는 모델을 물어 적어 두면,
//! 새 판이 나왔을 때 화면의 번호도 저절로 바뀐다. 모델을 부르지 않아 사용량은 들지 않는다.
use super::claude;
use super::link::Maker;
use crate::models;
use crate::note;
use crate::os::proc;
use crate::util::*;
use regex::Regex;
use serde_json::Value;
use std::collections::HashMap;
use std::sync::LazyLock;
use std::time::Duration;

const ASK: &[u8] = b"{\"type\":\"control_request\",\"request_id\":\"1\",\"request\":{\"subtype\":\"initialize\"}}\n";
const WAIT: Duration = Duration::from_secs(30);

pub fn look(m: &Maker) {
    let Some(p) = m.program() else { return };
    let mut args = ["-p", "--input-format", "stream-json", "--output-format", "stream-json", "--verbose", "--strict-mcp-config"].map(String::from).to_vec();
    args.extend(claude::lean());
    let args: Vec<&str> = args.iter().map(String::as_str).collect();
    // 프로젝트 설정이 끼지 않게 임시 폴더에서 묻는다
    match proc::output(m.command(&p, &args, &Value::Null).current_dir(std::env::temp_dir()), Some(ASK), WAIT) {
        Ok(o) => models::learn(read(&o.out)),
        Err(e) => note!("Claude 모델의 판을 묻지 못했어요: {e}"),
    }
}

/// 답에서 별칭 → 판 번호. 긴 이름(claude-opus-5-5)으로 고르는 줄은 이름에 번호가 있어 보지 않는다.
fn read(said: &str) -> HashMap<String, String> {
    static FULL: LazyLock<Regex> = LazyLock::new(|| Regex::new(r"^claude-([a-z]+)-(\d{1,2}(?:-\d{1,2})?)(?:-\d{8})?$").expect("고정 정규식"));
    let answers = said.lines().filter(|l| l.contains("control_response")).map(parse);
    let rows = answers.flat_map(|a| a["response"]["response"]["models"].as_array().cloned().unwrap_or_default());
    let known = rows.filter_map(|m| {
        let full = FULL.captures(st(&m["resolvedModel"]))?;
        (m["value"] == full[1]).then(|| (full[1].to_string(), full[2].replace('-', ".")))
    });
    known.collect()
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    #[test]
    fn each_alias_tells_its_version() {
        let row = |value: &str, full: &str| json!({"value": value, "resolvedModel": full});
        let rows = [
            row("default", "claude-opus-5-6"),
            row("opus", "claude-opus-5-6"),
            row("haiku", "claude-haiku-5-5-20261001"),
            row("fable", "claude-fable-6"),
            row("claude-opus-5-5", "claude-opus-5-5"),
        ];
        let said = format!("{{\"type\":\"system\"}}\n{}\n", json!({"type": "control_response", "response": {"response": {"models": rows}}}));
        let want = [("opus", "5.6"), ("haiku", "5.5"), ("fable", "6")].map(|(a, v)| (a.to_string(), v.to_string()));
        assert_eq!(read(&said), HashMap::from(want));
        assert!(read("모르는 말").is_empty());
    }
}
