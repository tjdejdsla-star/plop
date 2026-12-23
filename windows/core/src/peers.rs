//! 어느 컴퓨터인가(이름, 종류, 할 수 있는 것)와, 여러 컴퓨터를 한 목록으로(server/peers.py).
//! 폰은 컴퓨터마다 따로 이어 보므로 본체는 저를 알려 주기만 한다. 앱은 can 을 보고 이 컴퓨터에 없는 기능을 감춘다.
//! 컴퓨터끼리 잇기는 아직 없어 이 컴퓨터만 있다고 답하고, 붙이려 하면 그 까닭을 말한다.
use crate::link::pc_name;
use crate::prelude::*;

const NOT_YET: &str = pc!("다른 PC 를 붙이는 기능은 윈도우용 plop 에 아직 없어요.");

/// 컴퓨터마다 다를 수 있는 것: 앱이 아는 이름, 그것을 하는 조각. 조각이 들어 있으면 할 수 있다.
const CAN: [(&str, &str); 6] =
    [("screen", "macview"), ("allow", "macask"), ("terminal", "term"), ("awake", "awake"), ("ports", "ports"), ("update", "selfupdate")];

pub fn os() -> &'static str {
    match std::env::consts::OS {
        "macos" => "mac",
        os => os,
    }
}

fn can() -> Value {
    let have = crate::pieces::features();
    CAN.iter().map(|(name, piece)| (name.to_string(), json!(have.contains_key(*piece)))).collect::<Map<_, _>>().into()
}

/// 이 컴퓨터 한 대(GET /health 의 computer). 폰이 잇고 나서 한 번 읽는다.
pub fn me() -> Value {
    json!({"name": pc_name(), "os": os(), "version": crate::app::VERSION, "can": can()})
}

pub const PIECE: Piece = Piece {
    name: "peers",
    routes: |r| {
        r.get("/peers", |_, _| Ok(json!({"me": pc_name(), "computer": me(), "peers": [], "why": NOT_YET}).into()));
        r.get("/peers/all", |_, _| Ok(json!({"items": [], "macs": [pc_name()]}).into()));
        r.post("/peers", |_, _| bad(501, NOT_YET));
        r.post("/peers/{s}/forget", |_, _| bad(404, pc!("붙여 둔 PC 가 없어요.")));
    },
    ..Piece::NONE
};

#[cfg(test)]
mod tests {
    use super::*;
    use crate::testing::{without_english, Plop};

    #[test]
    fn a_computer_says_what_it_is_and_what_it_can_do() {
        crate::temp::data("peers");
        let p = Plop::new();
        let v = p.call("GET", "/health", json!({})).unwrap()["computer"].clone();
        assert_eq!((&v["os"], &v["can"]["terminal"], &v["can"]["awake"]), (&json!(os()), &json!(true), &json!(true)), "{v}");
        assert!(!st(&v["name"]).is_empty() && v["can"].as_object().is_some_and(|c| c.values().all(Value::is_boolean)));
        assert_eq!(p.call("GET", "/peers", json!({})).unwrap()["computer"], v);
        assert_eq!(p.call("POST", "/peers/%EC%84%9C%EC%9E%AC/forget", json!({})).unwrap_err(), 404);
        assert_eq!(without_english([NOT_YET, pc!("붙여 둔 PC 가 없어요.")]), [""; 0]);
    }
}
