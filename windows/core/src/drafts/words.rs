//! 시안을 내거나 고른 안으로 마무리하는 AI 에게 건네는 말(server/drafts.py 의 GUIDE·PICK_FOLLOW·AGAIN_FOLLOW).
use super::{read, want, Item, Rec};
use crate::prelude::*;

const KEYS: &str = "ABCDEFGHIJKLMNOPQRSTUVWXYZ";

const GUIDE: &str = r#"

[시안 {n}개로 만들기]
사용자의 최신 요청에서 고르는 대상과 수를 먼저 확인한다. 여러 완성 방향을 고르는 일에만 서로 다른 시안 {n}개를 만든다. 사용자가 정한 수와 형식을 우선한다. 내용의 후보를 듣거나 써 보는 일이면 요청에 맞는 결과를 만들고 아래 시안 파일 및 "시안:" 지시는 건너뛴다.
- 각 시안은 사용자가 판단할 대상 자체가 달라야 한다. 요청하지 않은 비교 페이지의 꾸밈만 바꾸지 않는다.
- 시안마다 따로 한 파일로 저장한다: `{drafts}/플롭-{id}-시안{k0}-짧은이름.html` 처럼 파일 이름에 시안 글자를 넣는다. 앞서 만든 시안 파일은 덮어쓰지 않는다. 화면·포스터·카드처럼 보는 것은 .html(한 파일, 바깥 글꼴·스크립트 없이), 그림이면 .png·.svg, 글이면 .md, 소리면 .mp3·.wav.
- HTML 시안은 열자마자 비교할 내용이 보이게 하고, 그 화면을 실제로 확인한 뒤 원본 이름 뒤에 .preview.png를 덧붙여 함께 저장한다. 예를 들어 a.html의 첫 모습은 a.html.preview.png다. 가로 640, 세로 400 창을 2배 선명도로 찍어 작은 카드에서도 글이 읽히게 하고(폰 화면 시안은 가로 390), 원본을 고치면 마지막에 다시 찍는다. 이 그림은 별도 결과물이나 시안으로 적지 않는다.
- 화면의 일부를 비교하는 HTML 시안은 전체 첫 모습 외에 달라지는 요소만 골라 a.html.focus.png로도 찍는다. 모든 안을 같은 배율로 맞추고 바깥 설명과 기기 틀은 빼되 요소 안 글·단추·그림은 자르지 않는다. 모서리 밖은 투명하게 두고 흰 여백이나 테두리를 덧대지 않는다. 원본을 수정하면 두 그림 모두 새로 찍는다. 이 그림도 별도 결과물로 적지 않는다.
- HTML 시안은 사용자 요청, 지정된 MCP·스킬의 콘셉트와 기존 양식을 따른다. 모양이 정해지지 않은 곳에만 plop의 여백과 조작 방식을 쓴다. 이름, 로고, 내용은 요청한 대상에 맞춘다. 너비 320, 390, 1280에서 첫 화면에 실제 크기의 글과 조작이 보이게 한다. 그림 안에 기기 틀이나 넓은 빈 테두리를 덧대지 않는다. 화면 크기에 맞춰 배치한다. 요구한 조작이 실제로 되는지 확인한다.
- 파일 안에는 그 시안만 담는다. "마음에 드는 것을 골라 주세요" 같은 말과 고르는 단추는 넣지 않는다(플롭 화면이 고르는 단추를 붙인다). 시안 이름이나 설명을 쪽 안에 크게 적지 않는다.
- 확인할 것이나 고르기에 시안 고르기를 적지 않는다(플롭이 알아서 붙인다).
- 마지막 답의 "요약:" 줄 바로 위에 시안마다 한 줄씩 적는다. 글자는 {keys} 를 차례로 쓴다.
  시안: {k0} | 이름(8자 안팎) | 무엇이 다른지 한 줄(30자 안팎) | 파일 경로({work_dir} 기준)
- 한 파일에는 한 주제의 한 안만 담는다. 다른 기능이나 전후 비교, 작업 설명을 이어 붙이지 않는다.
- 주제가 여럿이면 요청한 수를 주제마다 지킨다. 위 글자에 이어 알파벳을 중복 없이 쓰고 모든 줄 끝에 주제를 붙인다. 예를 들어 잠금 화면과 모아보기 각 3안은 A~C, D~F로 나눠 여섯 줄을 쓴다.
  시안: {k0} | 이름 | 한 줄 | 파일 경로 | 주제=잠금 화면
- "파일:" 줄에는 함께 만든 비교 문서나 보고서를 적는다. 별도 결과가 없을 때만 시안 {k0} 의 파일을 적는다. 시안 파일은 "보여 줄 것:"에 반복하지 않는다.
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
앞 시안과 방향이 분명히 다른 새 시안 {n}개를 만든다. 시안마다 따로 한 파일(`{drafts}/플롭-{id}-시안<글자>-짧은이름`)에 담고 고르는 단추나 고르라는 말은 넣지 않는다. 마지막 답의 "요약:" 위에 시안마다 "시안: 글자 | 이름 | 무엇이 다른지 한 줄 | 파일 경로" 한 줄을 적는다. "파일:" 에는 따로 만든 비교 문서나 보고서가 있으면 그 파일을, 없으면 새 시안 첫 파일을 적는다.
새 시안의 글자는 {keys} 를 쓴다(앞 시안 파일과 이름이 겹치지 않게). 앞 시안 파일은 그대로 둔다. 확인할 것에 고르기를 적지 않는다."#;

/// 카드에서 고르지 않고 말로 고쳐 달라고 한 차례에 덧붙인다. 이번 답에 적은 시안만 내 차례에 뜬다.
const REVISE: &str = r#"

[앞 시안을 고치는 차례]
사용자가 앞 시안({old})을 두고 새로 말했다. 앞 시안은 내 차례에서 내렸고, 이번 답에 적은 새 시안만 고를 수 있다.
- 앞 시안 파일은 고치거나 지우지 않는다. 고친 안과 새로 만든 안은 새 파일(`{drafts}/플롭-{id}-시안<글자>-짧은이름`)로 저장하고 글자는 {keys} 를 차례로 쓴다.
- 고친 안과 새로 만든 안은 하나뿐이어도 "요약:" 위에 "시안: 글자 | 이름 | 무엇이 다른지 한 줄 | 파일 경로" 한 줄씩 적는다. 사용자가 말한 수만큼만 만들고, 손대지 않은 앞 시안은 함께 적지 않는다.
- 하나로 좁혀 마무리하라는 말이면 그 하나만 다듬어 새 파일로 저장하고, "시안:" 줄 없이 "파일:"에 적는다.
- 앞 시안을 바꾸지 않았으면(물음에 답했거나 시안과 다른 것을 만들었으면) 앞 시안 줄만 글자와 파일 그대로 다시 적는다. 답만 했으면 "파일: 없음"으로 적는다. 그러면 앞 시안을 다시 고를 수 있다."#;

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
        let said = j.s("followup");
        return rec.filter(|r| new_words && r.goes_on(Some(said))).map_or_else(String::new, |r| revise(j.i("id"), &r, said));
    }
    let keys = fresh_keys(rec.as_ref(), n as usize);
    let id = j.i("id").to_string();
    let work = conf::work_dir().to_string_lossy().into_owned();
    fill(GUIDE, &[("n", &n.to_string()), ("id", &id), ("k0", &keys[0]), ("keys", &keys.join(", ")), ("work_dir", &work)])
}

fn revise(job: i64, rec: &Rec, said: &str) -> String {
    // 일하는 중에 보탠 말까지 모아 둔 것이 있으면 그것으로 본다
    let said = rec.note.as_deref().filter(|_| rec.state == "again").unwrap_or(said);
    if want::narrows(said) {
        return String::new();
    }
    let old: Vec<&str> = rec.items.iter().map(|i| i.key.as_str()).collect();
    let keys = fresh_keys(Some(rec), old.len().max(want::wanted(said).unwrap_or(0)).max(3)).join(", ");
    let mut text = fill(REVISE, &[("old", &old.join(", ")), ("id", &job.to_string()), ("keys", &keys)]);
    let groups = rec.groups();
    if groups.len() > 1 {
        text.push_str(&format!(
            "\n- 주제({})가 나뉜 시안이다. 시안 줄 끝마다 | 주제=주제이름 을 붙인다. 손대지 않은 주제는 적지 않아도 앞 시안이 그대로 남는다.",
            groups.join(", ")
        ));
    }
    if !rec.choices.is_empty() {
        text.push_str(&format!("\n- 이미 고른 것: {}. 바꿔 달라는 말이 없으면 이 선택은 그대로 살린다.", rec.selection()));
    }
    text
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

/// 시안 단추로 시작한 차례를 대화에 적을 사람의 말. 고른 안과 덧붙인 말만 남긴다. 단추로 시작한 것이 아니면 None.
pub fn pressed(told: &str) -> Option<String> {
    let after = |head: &str| told.lines().find_map(|l| l.split_once(head)).map(|(_, rest)| rest.trim());
    let (does, one) = if told.starts_with("[시안 다시]") {
        ("시안 다시 만들기".to_string(), true)
    } else if told.starts_with("[시안 고름]") {
        match after(" 고른 시안: ").and_then(|l| l.split_whitespace().next()) {
            Some(key) => (format!("{key}안으로 마무리"), true),
            None => ("고른 시안으로 마무리".into(), false), // 주제마다 고른 것은 덧붙인 말도 여럿이라 첫 말만 적지 않는다
        }
    } else {
        return None;
    };
    Some(match after("덧붙인 말: ").filter(|_| one) {
        Some(note) => format!("{does}\n{note}"),
        None => does,
    })
}

pub fn picked(job: i64, it: &Item, note: &str) -> String {
    fill(PICKED, &[("key", &it.key), ("name", &it.name), ("note", &added(note)), ("id", &job.to_string()), ("file", &it.path)])
}

pub fn again(job: i64, rec: &Rec, note: &str) -> String {
    if want::narrows(note) {
        return format!("[시안 다시]\n이번 요청의 결과와 형식을 우선한다. 별도 시안 고르기 없이 마무리하고 이전 파일은 보존한다.\n덧붙인 말: {note}");
    }
    let groups = rec.groups();
    let wanted = want::wanted(note);
    let n = wanted.map_or(rec.items.len(), |v| (v * groups.len()).min(KEYS.len()));
    let old: Vec<&str> = rec.items.iter().map(|i| i.key.as_str()).collect();
    let keys = fresh_keys(Some(rec), n).join(", ");
    let mut text = fill(AGAIN, &[("old", &old.join(", ")), ("note", &added(note)), ("n", &n.to_string()), ("id", &job.to_string()), ("keys", &keys)]);
    if groups.len() > 1 {
        let counts = groups
            .iter()
            .map(|g| {
                let count = wanted.unwrap_or_else(|| rec.items.iter().filter(|i| i.group == *g).count());
                format!("{g} {count}개")
            })
            .collect::<Vec<_>>();
        text.push_str(&format!("\n주제마다 별도 파일과 시안 줄로 나눈다. 각 줄 끝에 | 주제=주제이름 을 붙인다. {}", counts.join(", ")));
    }
    text
}
