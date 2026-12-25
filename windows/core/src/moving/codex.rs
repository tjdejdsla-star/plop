//! Codex 가 스스로 고른 모델의 이름. 옛 plop 은 일에 적지 않고 볼 때마다 Codex 의 기록에서 찾았다(server/codex_display.py).
//! 새 plop 은 할 때 적어 두니 지난 일에만 한 번 찾아 준다. 이어서 할 때 그 모델로 못 박지 않게 보이는 이름만 적는다.
use crate::models::{codex_label, valid_model};
use crate::prelude::*;
use rusqlite::{Connection, OpenFlags};

/// 이어서 하다 바뀐 모델을 앞 차례에 붙이지 않게, 그 일을 하던 때의 기록만 본다.
const ASK: &str = "SELECT model FROM threads WHERE id=?1 AND updated_at>=?2 AND (?3=0 OR updated_at<=?3+5)";

pub fn names(s: &Store) {
    let kept = conf::ai_home().join(".codex/state_5.sqlite");
    let Ok(codex) = Connection::open_with_flags(kept, OpenFlags::SQLITE_OPEN_READ_ONLY) else { return };
    let Ok(mut ask) = codex.prepare(ASK) else { return };
    for j in s.q("SELECT id,engine,pick,session_id,started,finished FROM jobs WHERE engine LIKE '%codex%' AND IFNULL(model,'')='' AND session_id>''", []) {
        let Ok(model) = ask.query_row((j.s("session_id"), j.i("started"), j.f("finished")), |r| r.get::<_, String>(0)) else { continue };
        let mut pick = j.json("pick");
        if !valid_model(&model) || valid_model(st(&pick["model"])) {
            continue;
        }
        if pick["engine"] != j.s("engine") {
            pick = json!({"engine": j.s("engine")});
        }
        pick["model_label"] = json!(codex_label(&model));
        s.x("UPDATE jobs SET pick=? WHERE id=?", (pick.to_string(), j.i("id")));
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_past_job_gets_the_model_codex_chose_then() {
        crate::temp::data("codex-names");
        let s = crate::store::memory_store();
        let add = |sid: &str, pick: &str| {
            s.ins("INSERT INTO jobs(title,status,engine,session_id,pick,started,finished) VALUES('일','done','codex',?,?,100,200)", (sid, pick))
        };
        let (one, later, own) = (add("a", ""), add("b", ""), add("a", r#"{"engine":"codex","model":"gpt-6"}"#));
        names(&s); // Codex 를 쓴 적이 없는 컴퓨터
        let at = conf::ai_home().join(".codex");
        std::fs::create_dir_all(&at).unwrap();
        let codex = Connection::open(at.join("state_5.sqlite")).unwrap();
        codex
            .execute_batch("CREATE TABLE threads(id,model,updated_at); INSERT INTO threads VALUES('a','gpt-6.3-astra',203),('b','gpt-6.3-astra',900)")
            .unwrap();
        names(&s);
        let shown = |id: i64| crate::models::display_pick(&s.job(id).unwrap())["model_label"].clone();
        assert_eq!([one, later, own].map(shown), ["GPT-6.3-astra", "모델 미확인", "GPT-6"]);
        assert!(s.job(one).unwrap().s("model").is_empty());
    }
}
