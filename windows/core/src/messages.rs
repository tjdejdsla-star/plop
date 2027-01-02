//! 다른 도우미와 주고받는 말(server.py 의 /msg 줄). 도우미가 물은 것에 화면에서 답하고, 읽었다고 적는다.
//! 말을 보내는 쪽은 `store.msg_send` 를 부른다.
use crate::prelude::*;

const NO_TEXT: &str = "보낼 글(text)이 비어 있어요.";

/// 도우미의 이름은 주소에도 들어가므로 짧은 영문만 받는다.
fn known(agent: &str) -> bool {
    (1..=40).contains(&agent.len()) && agent.bytes().all(|b| b.is_ascii_alphanumeric() || b == b'_' || b == b'-')
}

fn say(app: &A, rq: &Rq) -> Res {
    let d = rq.json()?;
    let Some(agent) = d["agent"].as_str().filter(|a| known(a)) else { return bad(400, "agent 가 필요해요.") };
    let text = st(&d["text"]).trim();
    if text.is_empty() {
        return bad(400, NO_TEXT);
    }
    match app.store.msg_reply(agent, text, d["reply_to"].as_i64(), d["option"].clone()) {
        Some(id) => Ok(json!({"id": id}).into()),
        None => bad(404, "그런 에이전트나 말이 없어요."),
    }
}

fn reply(app: &A, rq: &Rq) -> Res {
    let (d, id) = (rq.json()?, rq.n(0));
    let Some(asked) = app.store.one("SELECT * FROM msgs WHERE id=? AND dir='in'", [id]) else { return bad(404, "그 말을 찾지 못했어요.") };
    let written = Some(st(&d["text"]).trim()).filter(|t| !t.is_empty()).map(String::from);
    let options = asked.json("options");
    let text = match (&d["option"], d["option"].as_u64().and_then(|i| options.get(i as usize))) {
        (Value::Null, _) => written,
        (_, Some(picked)) => written.or_else(|| Some(st(picked).to_string())),
        _ => return bad(400, "option 은 보기의 번호(0부터)여야 해요."),
    };
    let Some(text) = text else { return bad(400, "답(text 또는 option)이 필요해요.") };
    match app.store.msg_reply(asked.s("agent"), &text, Some(id), d["option"].clone()) {
        Some(id) => Ok(json!({"id": id}).into()),
        None => bad(409, "이미 답했거나 끝난 질문이에요."),
    }
}

pub const PIECE: Piece = Piece {
    name: "msg",
    routes: |r| {
        r.get("/msgs", |app, rq| Ok(json!({"msgs": app.store.msg_list(rq.q_int("n", 100, 1, 300), rq.q("agent")), "agents": app.store.agent_list()}).into()));
        r.get("/msg/{n}", |app, rq| match app.store.one("SELECT * FROM msgs WHERE id=?", [rq.n(0)]) {
            Some(m) => Ok(app.store.msg_public(&m).into()),
            None => bad(404, "그 말을 찾지 못했어요."),
        });
        r.post("/msg", say);
        r.post("/msg/{n}/reply", reply);
        r.post("/msg/{n}/read", |app, rq| {
            app.store.msg_read(None, Some(rq.n(0)));
            ok()
        });
        r.post("/msg/read", |app, rq| {
            app.store.msg_read(rq.json()?["agent"].as_str(), None);
            ok()
        });
    },
    ..Piece::NONE
};

#[cfg(test)]
mod tests {
    use super::*;
    use crate::engines::test_app;
    use crate::store::NewMsg;

    fn post(app: &A, path: &str, body: Value) -> (u16, Value) {
        crate::http::test_call(app, "POST", path, body)
    }

    #[test]
    fn a_question_is_answered_once_by_its_number() {
        let app = test_app();
        let ask = app.store.msg_send(NewMsg {
            agent: "home".into(),
            text: "보낼까요?".into(),
            kind: "ask".into(),
            options: json!(["네", "아니요"]),
            ..NewMsg::default()
        });
        let path = format!("/msg/{ask}/reply");
        assert_eq!(post(app, &path, json!({"option": 7})).0, 400);
        assert_eq!(post(app, &path, json!({})).0, 400);
        let (code, said) = post(app, &path, json!({"option": 1}));
        assert_eq!(code, 200);
        assert_eq!(app.store.one("SELECT text FROM msgs WHERE id=?", [int(&said["id"])]).unwrap().s("text"), "아니요");
        assert_eq!(post(app, &path, json!({"text": "다시"})).0, 409);
        assert_eq!(post(app, "/msg/999999/reply", json!({"text": "네"})).0, 404);
    }

    #[test]
    fn what_was_read_is_no_longer_new() {
        let app = test_app();
        for text in ["하나", "둘"] {
            app.store.msg_send(NewMsg { agent: "reader".into(), text: text.into(), ..NewMsg::default() });
        }
        let unread = || app.store.n("SELECT COUNT(*) FROM msgs WHERE agent='reader' AND read=0", []);
        let first = app.store.n("SELECT MIN(id) FROM msgs WHERE agent='reader'", []);
        assert_eq!(post(app, &format!("/msg/{first}/read"), json!({})).0, 200);
        assert_eq!(unread(), 1);
        assert_eq!(post(app, "/msg/read", json!({"agent": "reader"})).0, 200);
        assert_eq!(unread(), 0);
    }

    #[test]
    fn only_a_helper_that_spoke_can_be_written_to() {
        let app = test_app();
        assert_eq!(post(app, "/msg", json!({"agent": "../x", "text": "안녕"})).0, 400);
        assert_eq!(post(app, "/msg", json!({"agent": "nobody", "text": "안녕"})).0, 404);
        assert_eq!(post(app, "/msg", json!({"agent": "nobody", "text": " "})).0, 400);
    }
}
