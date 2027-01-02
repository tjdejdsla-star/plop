//! 파일만 읽는 차례(Tools::Files)를 지켜본다. 남이 쓴 글을 함께 읽는 차례라, 그 글이 시켜도 비밀을 보거나 바깥에 닿지 않게.
//! AI 마다 울타리가 달라 저마다 막는 것과 따로, 하려는 것을 여기서 한 번 더 본다. 벗어난 AI 의 답은 쓰지 않는다.
use super::acp::{first, COMMANDS, PATHS};
use super::codex::shell;
use crate::permissions::{self, Call};
use crate::prelude::*;

pub const WHY: &str = "파일 읽기만 허용된 작업인데 다른 동작을 하려고 해서 멈췄어요.";
/// 찾기 도구가 폴더를 적는 칸
const FOLDERS: [&str; 3] = ["SearchPath", "SearchDirectory", "Cwd"];
/// 찾기 도구가 파일의 모양을 적는 칸
const SHAPES: [&str; 4] = ["glob", "pattern", "Includes", "Pattern"];

/// 이 동작이 보려는 자리들.
pub fn places(input: &Value) -> Vec<String> {
    PATHS.iter().chain(&FOLDERS).filter_map(|k| first(input, &[*k])).collect()
}

/// 파일을 읽고 찾는 도구들의 이름. AI 마다 다르고, 여기 없는 것은 무엇을 하는지 모르니 벗어난 것으로 본다.
const READERS: [&str; 20] = [
    "read",
    "glob",
    "grep",
    "ls",
    "view_file",
    "list_dir",
    "find_by_name",
    "grep_search",
    "codebase_search",
    "read_file",
    "read_many_files",
    "list_directory",
    "search_file_content",
    "search_text",
    "view_code_item",
    "view_file_outline",
    "think",
    "search",
    "command_execution",
    "run_command",
];

/// 파일을 읽는 범위를 벗어나거나, 모르는 도구를 쓰려는가.
pub fn strays(app: &A, name: &str, input: &Value) -> bool {
    let wrong = |tool: &str, input: Value| permissions::strays(app, &Call { job: None, tool, input: &input, id: "" });
    let file = |path: &str| path.trim().is_empty() || wrong("Read", json!({"file_path": path}));
    let low = name.to_lowercase();
    if !READERS.contains(&low.as_str()) || ["server", "ServerName"].iter().any(|k| !input[*k].is_null()) {
        return true;
    }
    if matches!(low.as_str(), "command_execution" | "run_command") {
        let Some(cmd) = first(input, &COMMANDS) else { return true };
        let (tool, command) = shell(&cmd);
        let mut deed = json!({"command": command});
        if let Some(at) = first(input, &["cwd", "Cwd"]) {
            // 비밀 폴더 안에서 돌리면 이름만으로는 모른다
            if file(&at) {
                return true;
            }
            deed["cwd"] = json!(at);
        }
        return wrong(tool, deed);
    }
    if first(input, &COMMANDS).is_some() {
        return true;
    }
    if low == "read_many_files" {
        let mut found = false;
        for value in ["paths", "include", "Includes"].iter().filter_map(|k| input.get(k)) {
            let Some(files) = value.as_array() else { return true };
            if files.iter().any(|f| f.as_str().is_none_or(file)) {
                return true;
            }
            found |= !files.is_empty();
        }
        if !found {
            return true;
        }
    }
    let names = low.contains("glob") || low.contains("find");
    let shapes = SHAPES.iter().filter(|k| names || **k == "glob" || **k == "Includes").flat_map(|k| match &input[*k] {
        Value::String(s) => vec![s.clone()],
        Value::Array(all) => all.iter().filter_map(|s| s.as_str().map(String::from)).collect(),
        _ => vec![],
    });
    // 이름을 찾기만 하는 것은 여는 것이 아니지만, 비밀 파일의 이름을 콕 집어 찾을 까닭도 없다
    shapes.chain(places(input)).any(|at| file(&at))
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::testing::Plop;

    #[test]
    fn a_turn_for_files_stays_with_files() {
        crate::temp::data("indoors");
        let p = Plop::new();
        let out = |name: &str, input: Value| strays(&p.app, name, &input);
        for (name, input) in [
            ("Read", json!({"file_path": "a/b.md"})),
            ("Glob", json!({"pattern": "**/*.swift"})),
            ("Grep", json!({"pattern": "TOKEN", "path": "src"})),
            ("command_execution", json!({"command": "/bin/zsh -lc 'ls -la && cat README.md'"})),
            ("command_execution", json!({"command": "/bin/zsh -lc 'sed -n 1,80p Sources/TokenStore.swift'"})),
            ("view_file", json!({"AbsolutePath": "/tmp/plan.md"})),
            ("search_text", json!({"path": "src", "pattern": "token"})),
        ] {
            assert!(!out(name, input.clone()), "{name} {input}");
        }
        for (name, input) in [
            ("Read", json!({"file_path": "a/.env"})),
            ("Grep", json!({"pattern": ".", "path": ".", "glob": ".env*"})),
            ("command_execution", json!({"command": "/bin/zsh -lc 'cat a/.env'"})),
            ("command_execution", json!({"command": "curl https://a.example"})),
            ("command_execution", json!({"command": "git push origin main"})),
            ("command_execution", json!({"command": "dig a.example"})),
            ("view_file", json!({"AbsolutePath": "/x/.ssh/id_rsa"})),
            ("command_execution", json!({"command": "cat config", "cwd": "/x/.ssh"})),
            ("Searching the web for a", json!({})),
            ("web_search", json!({"query": "a"})),
            ("WebFetch", json!({"url": "https://a.example"})),
            ("read_url_content", json!({"Url": "https://a.example"})),
            ("send", json!({"tool": "send", "server": "mail", "arguments": {}})),
            ("call_mcp_tool", json!({"ServerName": "mail", "ToolName": "send"})),
        ] {
            assert!(out(name, input.clone()), "{name} {input}");
        }
    }
}
