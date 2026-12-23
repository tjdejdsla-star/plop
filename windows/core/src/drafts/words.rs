//! 시안을 내거나 고른 안으로 마무리하는 AI 에게 건네는 말(server/drafts.py 의 GUIDE·PICK_FOLLOW·AGAIN_FOLLOW).
use super::{read, want, Item, Rec};
use crate::prelude::*;

const KEYS: &str = "ABCDEFGHIJKLMNOPQRSTUVWXYZ";

const GUIDE: &str = r#"

[시안 {n}개로 만들기]
이 일은 {who} 여러 안을 나란히 보고 마음에 드는 하나를 고르는 일이다. 하나만 만들지 말고, 서로 분명히 다른 시안 {n}개를 만든다.
- 시안끼리는 방향이 달라야 한다(구성, 분위기, 말투, 크기감 가운데 둘 이상). 색이나 글씨만 바꾼 것은 다른 시안이 아니다.
- 시안마다 따로 한 파일로 저장한다: `{drafts}/플롭-{id}-시안{k0}-짧은이름.html` 처럼 파일 이름에 시안 글자를 넣는다. 화면·포스터·카드처럼 보는 것은 .html(한 파일, 바깥 글꼴·스크립트 없이), 그림이면 .png·.svg, 글이면 .md, 소리면 .mp3·.wav.
- html 시안은 {who} 폰(너비 390)과 컴퓨터(너비 1280) 어디서 열어도 한눈에 보이게 만든다: `<meta name="viewport" content="width=device-width,initial-scale=1">` 를 넣고, 고정 너비 칸을 옆으로 늘어놓지 않는다(좁으면 아래로 내려가게 flex-wrap 이나 한 줄). 기기 화면을 흉내 낸 시안이면 기기 틀 하나가 화면 높이 안에 다 들어오게(max-height:100vh 에 맞춰 줄이기) 하고, 설명은 틀 아래로 둔다.
- 파일 안에는 그 시안만 담는다. "마음에 드는 것을 골라 주세요" 같은 말과 고르는 단추는 넣지 않는다(플롭 화면이 고르는 단추를 붙인다). 시안 이름이나 설명을 쪽 안에 크게 적지 않는다.
- 이번에는 설명 그림(-설명.svg)을 만들지 않는다.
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
    let n = rec.items.len();
    let old: Vec<&str> = rec.items.iter().map(|i| i.key.as_str()).collect();
    let keys = fresh_keys(Some(rec), n).join(", ");
    fill(AGAIN, &[("old", &old.join(", ")), ("note", &added(note)), ("n", &n.to_string()), ("id", &job.to_string()), ("keys", &keys)])
}
