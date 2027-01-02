//! Super 단계에서도 사람이 직접 확인하는 중요한 작업: 원본 지우기, 비밀, 보안, 결제, 배포.
use super::classify::shell_of;
use super::kinds::Kind;
use super::shell::{self, progs};
use regex::Regex;
use serde_json::Value;
use std::sync::LazyLock;

pub const IMPORTANT: &str = "중요한 작업";

static BUY: LazyLock<Regex> = LazyLock::new(|| {
    Regex::new(r"(?i)(?:^|[._/\s:-])(?:charge|pay|purchase|transfer_funds|send_money|confirm_payment|create_payment|submit_order|place_order|checkout_session)(?:$|[._/\s:-])|결제하기|송금하기|주문 확정|구매 확정").unwrap()
});
static TOOL_CHANGE: LazyLock<Regex> = LazyLock::new(|| {
    Regex::new(r"(?i)(?:^|[._/-])(?:(?:delete|destroy|permanently_delete|erase|remove)_(?:records?|files?|folders?|repository|repos?|projects?|messages?|accounts?|databases?|tables?|users?|resources?)|grant_access|set_permissions|make_public|share_publicly|invite_users?|send_(?:message|email|draft)|deploy_production|publish_release)(?:$|[._/-])").unwrap()
});
/// 되돌리기 어려운 개발 명령(배포, 올리기, 데이터베이스 지우기)
static RELEASE: LazyLock<Regex> = LazyLock::new(|| {
    Regex::new(concat!(
        r"(?i)(?:^|[\s;&|/])(?:sudo|mkfs(?:\.\w+)?|shutdown|reboot|terraform\s+(?:apply|destroy)|tofu\s+(?:apply|destroy)|git\s+(?:push|clean)|(?:npm|pnpm|yarn|bun|cargo)\s+publish|twine\s+upload|kubectl\s+(?:apply|replace|delete|patch|scale)|drop\s+(?:table|schema|database)|truncate\s+table",
        r"|gh\s+(?:repo\s+(?:delete|rename|transfer|edit)|release\s+(?:create|delete|upload)|pr\s+merge|api\b[^\n;&|]*\s(?:--method|-X)\s*(?:POST|PUT|PATCH|DELETE))",
        r"|(?:vercel|netlify|netlify-cli)(?:@[\w.^~-]+)?(?:\s+deploy|\s+--prod\w*|\s*$)|firebase\s+(?:deploy|hosting:channel:deploy)|(?:wrangler|fly(?:ctl)?|sls|serverless|gcloud\s+(?:app|run|functions)|supabase\s+functions)\s+(?:deploy|delete|publish|destroy)|wrangler\s+pages\s+(?:deploy|publish|project\s+delete)",
        r"|aws\s+(?:s3\s+(?:rm|rb|mv|cp|sync)|[a-z0-9-]+\s+(?:delete|terminate|destroy)-[\w-]+)|az\s+[\w -]*\b(?:delete|deploy)\b|azcopy\s+(?:copy|sync|remove)",
        r"|docker\s+(?:(?:image\s+|compose\s+)?push|(?:buildx\s+)?build\b[^\n;&|]*\s--push|(?:system|volume)\s+prune|compose\s+down\b[^\n;&|]*\s(?:-v|--volumes))",
        r"|clasp(?:@[\w.^~-]+)?\s+(?:push|deploy|redeploy|undeploy|version|create-version|(?:create|update|delete)-deployment)|(?:npm\s+run(?:-script)?|(?:pnpm|yarn|bun)(?:\s+run)?|make)\s+(?:deploy|publish|release)(?:[:-]\w+)?",
        r"|dotnet\s+nuget\s+push|nuget\s+push|prisma\s+migrate\s+reset|supabase\s+db\s+(?:reset|push)|rails\s+db:(?:drop|reset)|fastlane\s+\w+)(?:\s|$|[;&|])",
    ))
    .unwrap()
});

/// 시뮬레이터 하나를 콕 집어 끄고 지우는 것: 시험하는 기기이지 이 PC 나 원본이 아니다
static ONE_SIM: LazyLock<Regex> = LazyLock::new(|| Regex::new(r"^simctl (?:shutdown|erase|delete) [0-9A-Fa-f-]{36}$").unwrap());

/// 글에 배포 말이 보이면, 그 말이 정말 도는 프로그램의 것인지 본다(커밋 글이나 찾는 말은 아니다).
fn releases(sh: shell::Shell, cmd: &str) -> bool {
    if !RELEASE.is_match(cmd) || sh == shell::Shell::Bash && super::flow::note_target(cmd).is_some_and(super::flow::document) {
        return false;
    }
    let Some(res) = shell::scan(sh, cmd) else { return true };
    if res.fed || res.progs.is_empty() {
        return true;
    }
    res.progs.iter().any(|p| {
        if matches!(p.name.as_str(), "echo" | "printf" | "rg" | "grep" | "cat" | "less" | "write-output" | "select-string" | "findstr")
            || super::trial::dry(p)
            || ONE_SIM.is_match(&p.args.join(" ")) && p.name == "xcrun"
            || p.name == "git" && progs::git_args(&p.args).first().is_some_and(|a| a == "commit")
        {
            return false;
        }
        let wide = p.args.iter().any(|a| a.contains(char::is_whitespace));
        let line =
            format!("{} {}", p.name, p.args.iter().map(|a| if a.contains(char::is_whitespace) { "_" } else { a.as_str() }).collect::<Vec<_>>().join(" "));
        RELEASE.is_match(&line) || wide && RELEASE.is_match(&p.args.join(" "))
    })
}

/// 직접 확인해야 하면 그 까닭.
pub fn confirm(k: Kind, tool: &str, input: &Value) -> Option<String> {
    let why = match k {
        Kind::Secret => "비밀번호나 인증 정보와 관련된 일이에요. 꼭 필요한 범위인지 확인해 주세요.",
        Kind::System => "관리자 권한이나 보안 설정이 바뀔 수 있어요.",
        Kind::Send => "외부에 전송하거나 공개하면 되돌리기 어려워요. 대상과 내용을 확인해 주세요.",
        Kind::Outbox => "상대에게 바로 전달돼요. 받는 사람과 내용을 확인해 주세요.",
        Kind::Servers => "운영 중인 서비스에 영향을 줄 수 있어요.",
        Kind::Delete => "원본을 되돌리지 못할 수 있어요. 지울 대상을 확인해 주세요.",
        _ => "",
    };
    if !why.is_empty() {
        return Some(why.into());
    }
    let said = ["action", "label", "title", "target"].iter().filter_map(|x| input[*x].as_str()).collect::<Vec<_>>().join(" ");
    if BUY.is_match(tool) || matches!(k, Kind::Apps | Kind::Press | Kind::Tools) && BUY.is_match(&said) {
        return Some("결제나 송금은 금액과 대상을 직접 확인해야 해요.".into());
    }
    if TOOL_CHANGE.is_match(tool) {
        return Some("원본이나 다른 사람의 접근 권한에 영향을 줄 수 있어요. 대상을 확인해 주세요.".into());
    }
    let cmd = input["command"].as_str().unwrap_or("");
    let sh = shell_of(tool, input).or_else(|| tool.starts_with("mcp__").then_some(shell::Shell::Bash))?;
    (!cmd.is_empty() && releases(sh, cmd)).then(|| "시스템이나 외부 서비스에 영향을 줄 수 있는 명령이에요.".into())
}
