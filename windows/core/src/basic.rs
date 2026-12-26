//! 어느 기능에도 딸리지 않은 기본 주소: 건강 확인, 상태, 흐름.
use crate::app::{A, VERSION};
use crate::http::*;
use crate::i18n;
use crate::pieces::{features, Piece};
use serde_json::{json, Value};

fn health(app: &A, _: &Rq) -> Res {
    Ok(json!({
        "ok": true, "version": VERSION, "api": 1, "platform": std::env::consts::OS, "up": (crate::util::now() - app.born) as i64,
        "build": app.build, "features": features(), "computer": crate::peers::me(), "power": crate::awake::power(app),
    })
    .into())
}

fn state(app: &A, _: &Rq) -> Res {
    Ok(Reply::Json(Value::Object(crate::state::full(app))))
}

/// 열린 화면 하나의 흐름. ?part=1 이면 달라진 칸만, ?pulse=1 이면 살아 있다는 표시를 사건으로.
/// 화면의 언어를 알려 온 앱에는 /state 처럼 그 언어로 옮겨 보낸다. 웹 화면은 알려 오지 않고 스스로 옮긴다.
fn events(app: &A, rq: &Rq) -> Res {
    let seat = app.bus.join(rq.q_on("part"));
    app.bus.state(app.snapshot());
    app.bus.recall(&seat);
    let tongue = rq.headers.contains_key("x-plop-lang").then(i18n::lang).filter(|_| !i18n::is_ko());
    Ok(Reply::Events(seat, rq.q_on("pulse"), tongue))
}

/// 내 차례 화면이 묻는 것: 이 컴퓨터에 뜬 허용 창을 여기서 누를 수 있는가. Mac 에만 있는 기능이라 없다고 답한다. 화면은 열 분 뒤에나 다시 묻는다.
fn no_screen(_: &A, _: &Rq) -> Res {
    Ok(json!({"can": false, "rest": 600_000}).into())
}

pub const PIECE: Piece = Piece {
    name: "basic",
    routes: |r| {
        r.get("/health", health);
        r.get("/state", state);
        r.get("/events", events);
        r.get("/screen/asks.json", no_screen);
    },
    ..Piece::NONE
};

#[cfg(test)]
mod tests {
    use serde_json::json;

    #[test]
    fn the_page_is_told_that_prompts_on_this_pc_cannot_be_pressed_from_here() {
        let (code, said) = crate::http::test_call(crate::engines::test_app(), "GET", "/screen/asks.json", json!({}));
        assert_eq!((code, &said["can"]), (200, &json!(false)));
    }
}
