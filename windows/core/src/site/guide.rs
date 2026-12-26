//! AI 에게 자리를 알리는 말(server/worksite.py 의 guide·verify_note).
//! Mac 판은 AI 가 명령으로 자리를 여는데, 여기서는 plop 이 먼저 내어 그 안에서 시작하게 한다.
use super::rec::{self, owner, Site};
use crate::store::Row;
use serde_json::json;

/// 일 AI 에게 붙이는 [각자 자리] 안내. 자리가 없는 일이면 빈 글.
pub fn guide(j: &Row) -> String {
    let job = owner(j);
    let rec = rec::load(job);
    let Some(s) = rec.sites.iter().rfind(|s| s.state == rec::State::Open && s.standing()) else { return String::new() };
    let base = s.base_branch.as_deref().unwrap_or("가지 없음");
    let mut out = format!(
        "\n\n[각자 자리] 이 일은 원본 저장소가 아니라 이 일만의 자리에서 한다. 지금 서 있는 폴더가 그 자리다.\n- 자리 {} (가지 {}, 원본의 {base} 에서 시작)\n- 원본 {} (읽기만 한다)\n",
        quote(s, true),
        s.branch,
        quote(s, false),
    );
    out += "- 고치기·빌드·시험·화면 찍기를 모두 자리에서 한다. 지시에 원본 경로가 적혀 있으면 자리의 같은 파일로 읽는다. node_modules 처럼 다시 만들 수 있는 것은 자리에 없으니 필요하면 자리에서 설치한다.\n";
    out += "- 커밋은 해도 되고 안 해도 된다(끝나면 plop 이 남은 것을 커밋한다). 원본에 합치기(원본에서 merge·commit)는 하지 않는다. 끝나면 plop 이 원본에 합치고, 문제가 생기면 한 번에 되돌릴 수 있게 기록한다.\n";
    if !s.setup.is_empty() {
        out += &format!(
            "- 이 프로젝트의 준비 명령: {}. 자리에서 처음 빌드하거나 시험하기 전에 이 차례로 한 번 돌린다.\n",
            s.setup.iter().map(|c| format!("`{c}`")).collect::<Vec<_>>().join(" → ")
        );
    }
    if !s.shared.is_empty() {
        out += &format!(
            "- 원본의 것을 그대로 이어 둔 폴더: {}. 여기서 바꾸면 원본도 바뀌니 읽어 쓰기만 하고, 바꿔야 하면 링크를 떼고 자리에 새로 만든다.\n",
            s.shared.join(", ")
        );
    }
    out += "- 결과 글의 경로는 자리 경로로 적는다.";
    if !s.dirty.is_empty() {
        out += &format!("\n- 원본에는 사용자가 고치는 중이라 아직 저장하지 않은 파일이 있고, 자리에는 그 바뀜이 없다: {}. 필요하면 원본에서 읽어 보고, 같은 줄은 되도록 건드리지 않는다.", s.dirty.join(", "));
    }
    out
}

fn quote(s: &Site, site: bool) -> String {
    let p = if site { s.stand() } else { s.origin.join(&s.sub) };
    json!(p.to_string_lossy()).to_string()
}

/// 검토 AI 에게: 원본이 아니라 자리를 보게 한다.
pub fn review_note(j: &Row) -> String {
    let rec = rec::load(owner(j));
    let all: Vec<String> =
        rec.sites.iter().filter(|s| s.state.waits() && s.standing()).map(|s| format!("{} (원본 {})", s.stand().display(), s.origin.display())).collect();
    if all.is_empty() {
        return String::new();
    }
    format!(
        "\n\n[각자 자리] 이 일은 원본이 아닌 아래 자리에서 고쳤다. 원본이 아니라 이 자리를 열어 시험·빌드·화면을 본다(아직 원본에 합치기 전이다): {}",
        all.join("; ")
    )
}
