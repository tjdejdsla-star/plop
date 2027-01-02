//! 이어 둔 연결을 읽어 답하게 묻는다. 보기 도구만 열고, 읽은 글에 적힌 지시는 따르지 않게 한다.
use super::{find, known, open};
use crate::engines::{self, Fail, Req, Role, Tools, E};
use crate::prelude::*;
use std::time::Duration;

pub const ALL_CALENDARS: &str =
    "캘린더가 여럿일 수 있다. 목록과 기본 캘린더를 함께 부르고, 나머지 캘린더도 한 번에 나란히 부른다. 여러 곳에 적힌 같은 일정은 하나로 본다.";
pub const ERROR_NOTE: &str = " 도구가 오류를 내거나 연결이 풀려 읽지 못했으면 [{\"error\": \"오류 글 그대로\"}] 로만 답해요.";
const LIMIT: Duration = Duration::from_secs(150);

/// 읽지 못한 까닭.
#[derive(Debug, PartialEq)]
pub enum Miss {
    /// 볼 수 있는 AI 가 모두 한도로 쉰다. 연결은 그대로다
    Resting,
    Why(String),
}

impl Miss {
    pub fn text(self) -> String {
        match self {
            Miss::Resting => "AI 사용 한도 때문에 자동 확인을 잠시 멈췄어요.".into(),
            Miss::Why(why) => why,
        }
    }
}

/// 묻는 길. 시험에서는 정해 둔 답을 준다.
pub type Ask<'a> = &'a dyn Fn(&str, &str) -> Result<String, Miss>;

/// 이 연결을 모두 볼 수 있는 AI 와 열어 줄 도구.
pub fn seats(app: &A, kinds: &[&str]) -> Result<Vec<(E, Vec<String>)>, String> {
    let s = &app.store;
    for k in kinds.iter().filter_map(|k| find(k)) {
        if let Some(why) = k.shut(s) {
            return Err(why);
        }
    }
    let names: Vec<String> = known::holders(s, kinds.first().copied().unwrap_or_default());
    let tools = |engine: &str| -> Option<Vec<String>> {
        let each: Vec<Vec<String>> = kinds.iter().map(|k| known::readers(s, k, engine)).collect();
        each.iter().all(|t| !t.is_empty()).then(|| each.concat())
    };
    let seat = |name: &String| Some((engines::get(name).filter(|e| e.kind() == "claude_code" && e.available())?, tools(name)?));
    let list: Vec<_> = names.iter().filter_map(seat).collect();
    if list.is_empty() {
        let labels: Vec<&str> = kinds.iter().filter_map(|k| find(k)).map(|k| k.label).collect();
        return Err(format!("{} 연결을 볼 수 있는 AI 가 지금 없어요.", labels.join("·")));
    }
    Ok(list)
}

/// 한도로 쉬는 AI 는 건너뛰고 같은 연결이 있는 다음 AI 에게 묻는다.
pub fn ask(app: &A, kind: &str, prompt: &str) -> Result<String, Miss> {
    let mut resting = false;
    for (e, allow) in seats(app, &[kind]).map_err(Miss::Why)? {
        if engines::resting(app, e.name()).is_some() {
            resting = true;
            continue;
        }
        let req = Req {
            model: "haiku".into(),
            tools: Tools::Read,
            allow,
            light: true,
            cwd: conf::data(),
            limit: LIMIT,
            ..Req::new(Role::Plan, format!("{}\n{prompt}", open::clock()))
        };
        let out = engines::quiet(app, e.as_ref(), &req);
        match out.fail {
            None => return Ok(out.text),
            Some(Fail::Limit) => resting = true,
            Some(f) => return Err(Miss::Why(format!("연결을 읽지 못했어요({})", f.name()))),
        }
    }
    Err(if resting { Miss::Resting } else { Miss::Why("연결을 읽지 못했어요.".into()) })
}

/// 답에서 JSON 배열을 꺼낸다. 연결이 풀린 것은 조용히 '없음'으로 넘기지 않는다.
pub fn list(text: &str) -> Result<Vec<Value>, Miss> {
    let whole = text.find('[').zip(text.rfind(']')).and_then(|(from, to)| text.get(from..=to)).map(parse).unwrap_or_default();
    let rows: Vec<Value> = whole.as_array().into_iter().flatten().filter(|v| v.is_object()).cloned().collect();
    if let Some(bad) = rows.iter().find(|r| truthy(&r["error"]) && !truthy(&r["id"])) {
        let why = one_line(st(&bad["error"]));
        let off = ["connect", "연결", "auth", "login"].iter().any(|w| why.to_lowercase().contains(w));
        let say = if off { "연결이 풀려 있어요. claude.ai 설정의 커넥터에서 다시 연결해 주세요. " } else { "읽지 못했어요: " };
        return Err(Miss::Why(format!("{say}{}", head(&why, 120)).trim().into()));
    }
    Ok(rows)
}
