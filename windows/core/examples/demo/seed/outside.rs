//! 다른 AI 앱(Claude Code, Codex)에서 하던 대화. 찾기와 설정의 "가져오기"가 읽는다.
use plop_core::prelude::*;
use std::path::Path;

/// home 은 가짜 AI 들이 쓰는 사용자 폴더.
pub fn fill(home: &Path, ko: bool) -> std::io::Result<()> {
    let t = |a: &'static str, b: &'static str| if ko { a } else { b };
    let shop = home.join("bakery-order").to_string_lossy().into_owned();
    let user = |text: &str| json!({"type": "user", "cwd": shop, "sessionId": "0b1a5e0c-demo-4a11", "entrypoint": "cli", "message": {"content": text}});
    let hub = |text: &str| json!({"type": "assistant", "message": {"content": [{"type": "text", "text": text}]}});
    let claude = [
        user(t(
            "주문 페이지의 글씨가 작다는 손님이 있어. 얼마나 키우면 좋을까?",
            "A customer said the order page text is small. How much bigger should it be?",
        )),
        hub(t("본문을 17로 키우면 좋아요. 단추도 함께 커져야 해요.", "Make the body text 17. The buttons should grow with it.")),
        user(t("그럼 단추까지 같이 키워 줘", "Then make the buttons bigger too")),
        hub(t("둘 다 키웠어요. 작은 폰에서도 한 줄에 들어가요.", "Both are bigger now, and they still fit on one line on a small phone.")),
    ];
    write(&home.join(".claude/projects/-bakery-order/0b1a5e0c-demo-4a11.jsonl"), &claude)?;
    let said = |role: &str, text: &str| json!({"type": "response_item", "payload": {"type": "message", "role": role, "content": [{"type": "input_text", "text": text}]}});
    let codex = [
        json!({"type": "session_meta", "payload": {"id": "7c2d9f3e-demo-4b22", "cwd": shop, "originator": "codex_cli_rs"}}),
        said("user", t("영수증 글씨체를 고쳐 줘. 숫자가 잘 안 보여", "Fix the receipt font. The numbers are hard to read")),
        said("assistant", t("숫자 폭이 같은 글씨체로 바꿨어요.", "I switched to a font whose digits are all the same width.")),
    ];
    write(&home.join(".codex/sessions/2026/12/10/rollout-2026-12-10T10-00-00-7c2d9f3e-demo-4b22.jsonl"), &codex)
}

fn write(path: &Path, rows: &[Value]) -> std::io::Result<()> {
    std::fs::create_dir_all(path.parent().unwrap_or(path))?;
    std::fs::write(path, rows.iter().map(|r| format!("{r}\n")).collect::<String>())
}
