//! 이어서 시킨 차례의 단계. 말할 때 고른 단계는 그 말에만 쓰는 것이라, 처음 맡길 때 고른 것을 다음 말이 물려받지 않는다.
use super::levels::{effective, facts, picked, stored, Level};
use crate::conf;
use crate::store::{Row, Store};
use serde_json::json;

/// 이 차례의 말에 고른 단계. 고르지 않았으면 None.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Round(pub Option<Level>);

fn key(job: i64) -> String {
    format!("reqperm:round:{job}")
}

/// 이 일이 이어서 시킨 차례면 그 차례. 처음 맡긴 그대로면 None.
pub fn of(s: &Store, job: i64) -> Option<Round> {
    let v = s.get(&key(job));
    v.is_string().then(|| Round(picked(&v)))
}

/// 새로 한 말로 차례를 연다.
pub fn open(s: &Store, job: i64, level: Option<Level>) {
    s.set(&key(job), json!(level.map_or("", Level::id)));
}

/// 맡긴 일이 이 일에 시킨 말의 단계: 이 일의 지금 단계와 기본 단계 가운데 좁은 쪽.
/// 넓은 단계로 도는 일에 시켜서 스스로 권한을 넓히는 길을 막는다.
pub fn narrow(s: &Store, j: &Row) -> Level {
    let c = conf::get();
    effective(&c, s, &facts(s, Some(j))).0.min(stored(&c))
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::store::{memory_store, NewJob};

    fn now(s: &Store, c: &serde_json::Value, id: i64) -> Level {
        effective(c, s, &facts(s, s.job(id).as_ref())).0
    }

    #[test]
    fn a_level_picked_for_one_line_ends_with_that_line() {
        let s = memory_store();
        let entry = s.add_entry("표 만들어 줘", "hub", None);
        let id = s.add_job(NewJob { entry: Some(entry), raw: "표 만들어 줘".into(), ..Default::default() });
        s.set(&format!("reqperm:entry:{entry}"), "read");
        let c = json!({"perm_level": "basic"});
        assert_eq!(now(&s, &c, id), Level::Read, "처음 맡긴 말에 고른 것");
        open(&s, id, None);
        assert_eq!(now(&s, &c, id), Level::Basic, "다음 말에는 물려주지 않는다");
        open(&s, id, Some(Level::Super));
        assert_eq!(now(&s, &c, id), Level::Super);
        let own = json!({"perm_level": "basic", "perm_jobs": {id.to_string(): "auto"}});
        assert_eq!(now(&s, &own, id), Level::Super, "그 말에 고른 것이 일에 정해 둔 것보다 앞선다");
        open(&s, id, None);
        assert_eq!(now(&s, &own, id), Level::Auto);
    }
}
