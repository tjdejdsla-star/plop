//! 적용 제안: 이 메모를 어느 프로젝트에 어떻게 써 볼지(server/linkmemo.py _clean_proposals·programs·match_program).
use crate::memory;
use crate::prelude::*;
use regex::Regex;
use std::sync::LazyLock;

pub const MOST: usize = 3;
/// 화면의 프로젝트 고르기에 싣는 수
const PROGRAMS: usize = 24;

fn field(v: &str, most: usize) -> String {
    let t = one_line(v.trim_matches([' ', '"', '\'', '“', '”', '‘', '’']));
    if ["없음", "없어요", "none", "null", "-"].contains(&t.to_lowercase().as_str()) {
        String::new()
    } else {
        head(&t, most)
    }
}

/// 적힌 칸 하나를 다듬는다("없음"은 빈 글이다).
pub fn clean_field(v: &str, most: usize) -> String {
    field(v, most)
}

/// 제안 목록을 다듬는다: 할 일이 없는 것, 같은 것, 비밀이 든 것은 뺀다. "프로젝트 | 할 일 | 효과" 글도 받는다.
pub fn clean<'a>(raw: impl IntoIterator<Item = &'a Value>) -> Vec<Value> {
    let mut out: Vec<Value> = vec![];
    for it in raw {
        let (program, idea, why) = match it {
            Value::String(t) => {
                let mut p = t.split('|');
                let mut next = || p.next().unwrap_or("").to_string();
                (next(), next(), next())
            }
            _ => {
                let pick = |keys: &[&str]| keys.iter().map(|k| st(&it[*k])).find(|v| !v.is_empty()).unwrap_or("").to_string();
                (pick(&["program"]), pick(&["idea", "line", "apply"]), pick(&["why", "effect"]))
            }
        };
        let (program, idea, why) = (field(&program, 40), field(&idea, 220), field(&why, 160));
        let same = |o: &Value| st(&o["program"]).eq_ignore_ascii_case(&program) && squeeze(st(&o["idea"])) == squeeze(&idea);
        if idea.is_empty() || [&program, &idea, &why].iter().any(|t| memory::secret(t)) || out.iter().any(same) {
            continue;
        }
        let mut one = json!({"program": program, "idea": idea});
        if !why.is_empty() {
            one["why"] = json!(why);
        }
        out.push(one);
        if out.len() == MOST {
            break;
        }
    }
    out
}

/// 빈칸과 마침표만 다른 글은 같은 글이다.
pub fn squeeze(s: &str) -> String {
    s.chars().filter(|c| !c.is_whitespace() && *c != '.').flat_map(char::to_lowercase).collect()
}

/// 메모 줄에 적힌 제안. 예전 메모는 할 일 한 줄만 있다.
pub fn of(m: &Row) -> Vec<Value> {
    let kept = m.json("proposals");
    let list = clean(kept.as_array().into_iter().flatten());
    if list.is_empty() && m.b("apply_plan") {
        clean([&json!({"program": m.s("program"), "idea": m.s("apply_plan")})])
    } else {
        list
    }
}

/// 화면에 보이는 제안. 고른 번호도 이 차례로 읽는다.
/// '해 본다면'과 같은 말은 두 번 보이지 않게 빼고, 쓸 곳이 아직 '구상'이면 하나도 보이지 않는다.
pub fn shown(m: &Row) -> Vec<Value> {
    let think = m.json("think");
    if st(&think["where"]).contains("구상") {
        return vec![];
    }
    let step = squeeze(st(&think["step"]));
    of(m).into_iter().filter(|p| step.is_empty() || squeeze(st(&p["idea"])) != step).collect()
}

/// 지금 하고 있는 프로젝트 이름들. plop 자신도 하나다.
pub fn programs(s: &Store) -> Vec<String> {
    let mut out = vec!["plop".to_string()];
    for r in s.q("SELECT name FROM projects WHERE state='on' ORDER BY updated DESC LIMIT 60", []) {
        let name = head(&one_line(r.s("name")), 30);
        if !name.is_empty() && !out.iter().any(|o| key(o) == key(&name)) {
            out.push(name);
        }
    }
    out.truncate(PROGRAMS);
    out
}

fn key(name: &str) -> String {
    name.chars().filter(|c| !c.is_whitespace() && !"/-_·".contains(*c)).flat_map(char::to_lowercase).collect()
}

/// 글에 이름이 나온 프로젝트. 여럿이면 가장 긴 이름.
pub fn named_in(s: &Store, text: &str) -> String {
    static PLOP: LazyLock<Regex> = LazyLock::new(|| Regex::new(r"(?i)\bplop\b|플롭").unwrap());
    if PLOP.is_match(text) {
        return "plop".into();
    }
    let text = key(text);
    let hit = |p: &String| Some(key(p)).filter(|k| k.chars().count() >= 2).is_some_and(|k| text.contains(&k));
    programs(s).into_iter().filter(hit).max_by_key(|p| p.chars().count()).unwrap_or_default()
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::store::memory_store;

    #[test]
    fn offers_are_cleaned() {
        let raw = json!(["여행 | 지도에 길 넣기 | 헤매지 않음", {"program": "여행", "idea": "지도에 길  넣기."}, {"idea": "없음"}, {"idea": "비밀번호 바꾸기"}, "|글만"]);
        assert_eq!(
            clean(raw.as_array().unwrap()),
            [json!({"program": "여행", "idea": "지도에 길 넣기", "why": "헤매지 않음"}), json!({"program": "", "idea": "글만"})]
        );
    }

    #[test]
    fn a_project_is_found_by_its_name_in_the_words() {
        let s = memory_store();
        for n in ["여행", "여행 지도"] {
            s.x("INSERT INTO projects(name,state,updated) VALUES(?,'on',1)", [n]);
        }
        assert_eq!(named_in(&s, "이거 여행지도에 넣자"), "여행 지도");
        assert_eq!(named_in(&s, "플롭에 넣자"), "plop");
        assert_eq!(named_in(&s, "모르는 것"), "");
    }
}
