//! 이름으로 알아듣는 연결 서비스를 잇는다. 로그인은 사람이 claude.ai 의 커넥터 화면에서 하고, plop 은 이어졌는지만 본다.
use super::card::{self, act};
use super::servers;
use super::Live;
use crate::prelude::*;
use crate::threads::text::rx;
use regex::Regex;
use std::sync::LazyLock;

pub const LOGIN: &str = "https://claude.ai/settings/connectors";

pub struct Service {
    pub key: &'static str,
    pub name: &'static str,
    /// 사람이 부르는 말과 MCP 서버의 이름에서 찾는 꼴
    pub words: &'static str,
    /// Claude Code 에 바로 달 때의 주소. 비었으면 claude.ai 에서만 잇는다
    url: &'static str,
}

const fn service(key: &'static str, name: &'static str, words: &'static str, url: &'static str) -> Service {
    Service { key, name, words, url }
}

pub const SERVICES: [Service; 9] = [
    service("notion", "Notion", "notion|노션", "https://mcp.notion.com/mcp"),
    service("linear", "Linear", "linear|리니어", "https://mcp.linear.app/mcp"),
    service("atlassian", "Jira·Confluence", "jira|지라|atlassian|아틀라시안|confluence|컨플루언스", "https://mcp.atlassian.com/v1/sse"),
    service("slack", "Slack", "slack|슬랙", "https://mcp.slack.com/mcp"),
    service("github", "GitHub", "github|깃허브|깃헙", "https://api.githubcopilot.com/mcp/"),
    service("figma", "Figma", "figma|피그마", "https://mcp.figma.com/mcp"),
    service("drive", "Google 드라이브", r"drive|드라이브|구글\s*(문서|시트)", ""),
    service("calendar", "Google 캘린더", "calendar|캘린더", ""),
    service("mail", "Gmail", "gmail|지메일|메일", ""),
];

static WORDS: LazyLock<Vec<Regex>> = LazyLock::new(|| SERVICES.iter().map(|s| Regex::new(&format!("(?i){}", s.words)).expect("고정 정규식")).collect());
rx!(WANTS, r"(?i)(연결|이어|잇|붙여|붙이|connect)\s*(해|줘|주|하|좀|봐|달)");

/// 글에서 처음 나오는 서비스.
pub fn named(text: &str) -> Option<&'static Service> {
    SERVICES.iter().zip(WORDS.iter()).find(|(_, re)| re.is_match(text)).map(|(s, _)| s)
}

/// "노션 연결해 줘" 처럼 한 줄로 이어 달라는 말이면 그 서비스.
pub fn wanted(text: &str) -> Option<&'static Service> {
    let t = text.trim();
    // 주소가 함께 오면 그 자리의 것을 받아 붙이라는 말이다
    if t.is_empty() || t.contains('\n') || t.contains("://") || t.chars().count() > 80 || !WANTS.is_match(t) {
        return None;
    }
    named(t)
}

/// 이어 둔 서비스의 것을 쓰라는 말이 들어 있나. 들어 있으면 AI 계정의 커넥터를 함께 켠다.
pub fn speaks(text: &str) -> bool {
    // 메일과 캘린더, 드라이브는 엔진이 제 말로 알아본다
    named(text).is_some_and(|s| !s.url.is_empty() && s.key != "github")
}

pub fn find(key: &str) -> Option<&'static Service> {
    SERVICES.iter().find(|s| s.key == key)
}

/// 지금 어떤지(ready, login, install, unknown)와 이어진 이름.
pub fn state_of(app: &A, s: &Service) -> (&'static str, String) {
    let at = SERVICES.iter().position(|x| x.key == s.key).unwrap_or(0);
    let live = app.of::<Live>();
    let status = live.servers.lock();
    let Some(rows) = &status.rows else { return ("unknown", String::new()) };
    let mine: Vec<_> = rows.iter().filter(|(n, _)| WORDS[at].is_match(n)).collect();
    let best = mine.iter().find(|(_, st)| *st == "ready").or(mine.first());
    best.map_or(("install", String::new()), |(n, st)| (*st, n.clone()))
}

fn about(s: &Service) -> String {
    format!("connect:{}", s.key)
}

/// 이어져 있으면 그렇다고, 아니면 잇는 카드를 낸다.
pub fn connect(app: &A, s: &'static Service) -> Value {
    servers::look(app);
    let (state, via) = state_of(app, s);
    if state == "ready" {
        card::close(&app.store, &about(s), &format!("{} 이어졌어요.", s.name), "done");
        return json!({"state": "ready", "text": format!("{} 이미 이어져 있어요 ({via}). 일에서 그대로 써요.", tie(s.name, "은", "는")), "card": null});
    }
    let how = format!("claude.ai 설정 > 커넥터에서 {} 찾아 연결을 누르면 돼요. 연결한 뒤 이 카드의 '다시 확인'을 누르면 바로 써요.", tie(s.name, "을", "를"));
    let text = if state == "login" {
        format!("{} 로그인이 풀렸어요. 다시 이어 주세요.", s.name)
    } else {
        format!("{} 이어 주세요.", tie(s.name, "을", "를"))
    };
    let direct =
        if s.url.is_empty() { String::new() } else { format!("\nClaude Code 에 바로 달려면: claude mcp add --transport http {} {}", s.key, s.url) };
    let card = card::open(
        app,
        card::New {
            kind: "connect",
            about: about(s),
            title: format!("연결: {}", s.name),
            line: format!("{text}\n{how}{direct}"),
            text: text.clone(),
            sub: how.clone(),
            acts: json!([
                {"id": "open", "label": "연결하러 가기", "url": LOGIN},
                act("check", "다시 확인", format!("/extend/connect/{}/check", s.key)),
                act("drop", "그만두기", format!("/extend/connect/{}/drop", s.key)),
            ]),
            place: json!({"how": how, "label": "claude.ai 커넥터", "url": LOGIN}),
        },
    );
    json!({"state": state, "text": text, "card": card})
}

pub fn drop(app: &A, key: &str) {
    card::close(&app.store, &format!("connect:{key}"), "연결은 그만뒀어요.", "dropped");
}

/// 이어진 서비스의 카드를 저절로 내린다.
pub fn settle(app: &A) {
    for s in SERVICES.iter().filter(|s| state_of(app, s).0 == "ready") {
        card::close(&app.store, &about(s), &format!("{} 이어졌어요. 이제 일에서 써요.", s.name), "done");
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_wish_to_connect_names_a_service() {
        for (text, key) in
            [("노션 연결해 줘", "notion"), ("지라 좀 이어 줘", "atlassian"), ("connect 해 줘 github", "github"), ("구글 캘린더 연결해 줘", "calendar")]
        {
            assert_eq!(wanted(text).map(|s| s.key), Some(key), "{text}");
        }
        for no in ["노션이 뭐야", "회의록 이어 줘", "노션 연결해 줘\n그리고 이것도"] {
            assert!(wanted(no).is_none(), "{no}");
        }
    }
}
