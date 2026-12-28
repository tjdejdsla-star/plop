//! 시안을 내거나 고른 안으로 마무리하는 AI 에게 건네는 말(server/drafts.py 의 GUIDE·PICK_FOLLOW·AGAIN_FOLLOW).
use super::{read, want, Item, Rec};
use crate::prelude::*;

const KEYS: &str = "ABCDEFGHIJKLMNOPQRSTUVWXYZ";

const GUIDE: &str = r#"

[시안 {n}개로 만들기]
사용자의 최신 요청에서 고르는 대상과 수를 먼저 확인한다. 여러 완성 방향을 고르는 일에만 서로 다른 시안 {n}개를 만든다. 사용자가 정한 수와 형식을 우선한다. 내용의 후보를 듣거나 써 보는 일이면 요청에 맞는 결과를 만들고 아래 시안 파일 및 "시안:" 지시는 건너뛴다.
- 각 시안은 사용자가 판단할 대상 자체가 달라야 한다. 요청하지 않은 비교 페이지의 꾸밈만 바꾸지 않는다.
- 시안마다 따로 한 파일로 저장한다: `{drafts}/플롭-{id}-시안{k0}-짧은이름.html` 처럼 파일 이름에 시안 글자를 넣는다. 화면·포스터·카드처럼 보는 것은 .html(한 파일, 바깥 글꼴·스크립트 없이), 그림이면 .png·.svg, 글이면 .md, 소리면 .mp3·.wav.
- HTML 시안은 사용자 요청, 지정된 MCP·스킬의 콘셉트와 기존 양식을 따른다. 모양이 정해지지 않은 곳에만 plop의 여백과 조작 방식을 쓴다. 이름, 로고, 내용은 요청한 대상에 맞춘다. 너비 320, 390, 1280에서 첫 화면에 실제 크기의 글과 조작이 보이게 한다. 그림 안에 기기 틀이나 넓은 빈 테두리를 덧대지 않는다. 화면 크기에 맞춰 배치한다. 요구한 조작이 실제로 되는지 확인한다.
- 파일 안에는 그 시안만 담는다. "마음에 드는 것을 골라 주세요" 같은 말과 고르는 단추는 넣지 않는다(플롭 화면이 고르는 단추를 붙인다). 시안 이름이나 설명을 쪽 안에 크게 적지 않는다.
- 확인할 것이나 고르기에 시안 고르기를 적지 않는다(플롭이 알아서 붙인다).
- 마지막 답의 "요약:" 줄 바로 위에 시안마다 한 줄씩 적는다. 글자는 {keys} 를 차례로 쓴다.
  시안: {k0} | 이름(8자 안팎) | 무엇이 다른지 한 줄(30자 안팎) | 파일 경로({work_dir} 기준)
- "파일:" 줄에는 시안 {k0} 의 파일을 적는다.
"#;

/// 이 두 머리로 시작하는 말은 시안 고르기가 만든 것이다(work::prompt 가 앞 결과 안내를 겹쳐 붙이지 않는다).
const PICKED: &str = r#"[시안 고름]
{who} 고른 시안: {key} 「{name}」{note}
이 안을 바탕으로 마무리한다.
- 고른 시안을 다듬어 최종 결과물을 새 파일로 만든다: `{drafts}/플롭-{id}-최종-짧은이름` + 알맞은 확장자. 고른 시안 파일: {file}
- 덧붙인 말이 있으면 그대로 반영한다. 다른 시안의 좋은 점을 가져오라는 말이면 그 시안 파일도 읽는다.
- 원래 부탁에 고른 뒤의 다음 단계(인쇄용 파일, 앱이나 화면에 넣기, 글 다듬기 등)가 있으면 그것까지 한다.
- 다른 시안 파일은 지우거나 옮기지 않는다. 이번에는 새 시안을 만들지 않고 "시안:" 줄도 쓰지 않는다.
- 끝맺는 형식(요약: / 파일:)은 그대로 지키고, 요약 첫머리에 "{key}안으로" 처럼 무엇을 골라 마무리했는지 적는다."#;

const AGAIN: &str = r#"[시안 다시]
{who} 앞 시안({old}) 모두 마음에 들지 않는다고 했다.{note}
앞 시안과 방향이 분명히 다른 새 시안 {n}개를 만든다. 형식은 처음과 같다: 시안마다 따로 한 파일(`{drafts}/플롭-{id}-시안<글자>-짧은이름`), 고르는 단추나 고르라는 말은 넣지 않고, 마지막 답의 "요약:" 위에 시안마다 "시안: 글자 | 이름 | 무엇이 다른지 한 줄 | 파일 경로" 한 줄, "파일:" 에는 새 시안 첫 파일.
새 시안의 글자는 {keys} 를 쓴다(앞 시안 파일과 이름이 겹치지 않게). 앞 시안 파일은 그대로 둔다. 확인할 것에 고르기를 적지 않는다."#;

fn fill(text: &str, with: &[(&str, &str)]) -> String {
    let owner = conf::owner_name();
    let who = format!("{owner}{}", if jong(&owner) { "이" } else { "가" });
    let out = text.replace("{who}", &who).replace("{drafts}", &conf::drafts());
    with.iter().fold(out, |t, (k, v)| t.replace(&format!("{{{k}}}"), v))
}

/// 일을 시킬 때 덧붙이는 말. 시안이 필요 없거나 이미 시안을 낸 일이면 빈 글.
pub fn guide(s: &Store, j: &Row, new_words: bool) -> String {
    if read::never(j) || j.s("followup").trim_start().starts_with('[') {
        return String::new();
    }
    let rec = Rec::of(s, j.i("id"));
    let n = match (new_words, &rec) {
        (true, _) => want::asked(j.s("followup")),
        (false, Some(_)) => 0,
        (false, None) => want::of(s, j),
    };
    if n < 2 {
        return String::new();
    }
    let keys = fresh_keys(rec.as_ref(), n as usize);
    let id = j.i("id").to_string();
    let work = conf::work_dir().to_string_lossy().into_owned();
    fill(GUIDE, &[("n", &n.to_string()), ("id", &id), ("k0", &keys[0]), ("keys", &keys.join(", ")), ("work_dir", &work)])
}

/// 앞 시안과 겹치지 않는 글자.
fn fresh_keys(rec: Option<&Rec>, n: usize) -> Vec<String> {
    let used: Vec<&str> = rec.into_iter().flat_map(Rec::all).map(|i| i.key.as_str()).collect();
    let all = || KEYS.chars().map(String::from);
    let free: Vec<String> = all().filter(|k| !used.contains(&k.as_str())).take(n).collect();
    if free.len() == n {
        free
    } else {
        all().take(n).collect()
    }
}

fn added(note: &str) -> String {
    if note.is_empty() {
        String::new()
    } else {
        format!("\n덧붙인 말: {note}")
    }
}

pub fn picked(job: i64, it: &Item, note: &str) -> String {
    fill(PICKED, &[("key", &it.key), ("name", &it.name), ("note", &added(note)), ("id", &job.to_string()), ("file", &it.path)])
}

pub fn again(job: i64, rec: &Rec, note: &str) -> String {
    if want::direct(note) {
        return format!("[시안 다시]\n이번 요청의 결과와 형식을 우선한다. 별도 시안 고르기 없이 마무리하고 이전 파일은 보존한다.\n덧붙인 말: {note}");
    }
    let n = want::said(note).map_or(rec.items.len(), |v| v as usize);
    let old: Vec<&str> = rec.items.iter().map(|i| i.key.as_str()).collect();
    let keys = fresh_keys(Some(rec), n).join(", ");
    fill(AGAIN, &[("old", &old.join(", ")), ("note", &added(note)), ("n", &n.to_string()), ("id", &job.to_string()), ("keys", &keys)])
}
