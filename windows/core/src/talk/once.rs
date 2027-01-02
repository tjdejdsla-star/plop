//! 같은 보내기 번호(rid)로 두 번 와도 한 번만 받는다(server/server.py SentOnce).
//! 끝난 답은 표 capture_receipts 에 남아, 다시 켠 뒤에 같은 번호가 와도 같은 답을 준다.
use crate::prelude::*;

const KEEP: i64 = 300;
const WAIT: f64 = 60.0;

pub(crate) fn start(s: &Store) {
    s.script("CREATE TABLE IF NOT EXISTS capture_receipts(rid TEXT PRIMARY KEY, digest TEXT NOT NULL, reply TEXT)");
    s.add_column("capture_receipts", "origin", "TEXT");
    crate::peers::delivery::init(s);
    // 다른 컴퓨터로 보낸 도중 끊겼다면 원래 목적지의 접수만 조회한다.
    s.x("DELETE FROM capture_receipts WHERE (reply IS NULL OR reply='null') AND rid IN (SELECT rid FROM capture_routes)", []);
    // 여기서 받다가 꺼진 것은 다시 실행하지 않는다
    s.x("UPDATE capture_receipts SET reply='null' WHERE reply IS NULL", []);
    trim(s);
}

pub(crate) fn trim(s: &Store) {
    s.x(
        "DELETE FROM capture_receipts WHERE rowid IN (SELECT rowid FROM capture_receipts WHERE reply IS NOT NULL ORDER BY rowid DESC LIMIT -1 OFFSET ?)",
        [KEEP],
    );
}

pub fn valid(rid: &str) -> bool {
    (8..=64).contains(&rid.len()) && rid.bytes().all(|b| b.is_ascii_alphanumeric() || b == b'_' || b == b'-')
}

/// 받는 중인 자리. 끝을 적지 못하고 사라지면(잘못되면) '모름'으로 닫아 다시 실행되지 않게 한다.
struct Open<'a> {
    s: &'a Store,
    rid: &'a str,
}

impl Drop for Open<'_> {
    fn drop(&mut self) {
        self.s.x("UPDATE capture_receipts SET reply='null' WHERE rid=? AND reply IS NULL", [self.rid]);
    }
}

/// 번호가 있으면 한 번만 부르고 같은 답을 준다. 없거나 꼴이 다르면 그냥 부른다.
pub fn run(s: &Store, body: &Map<String, Value>, receive: impl FnOnce() -> Result<Value, Bad>) -> Result<Value, Bad> {
    scoped(s, body, "", receive)
}

pub(crate) fn scoped(s: &Store, body: &Map<String, Value>, origin: &str, receive: impl FnOnce() -> Result<Value, Bad>) -> Result<Value, Bad> {
    let Some(rid) = body.get("rid").and_then(Value::as_str).filter(|r| valid(r)) else { return receive() };
    let digest = digest(body);
    if s.x("INSERT OR IGNORE INTO capture_receipts(rid,digest,origin) VALUES(?,?,?)", (rid, &digest, origin)) == 0 {
        return seen(s, rid, &digest, origin);
    }
    let open = Open { s, rid };
    match receive() {
        Ok(out) => {
            s.x("UPDATE capture_receipts SET reply=? WHERE rid=?", (out.to_string(), rid));
            trim(s);
            drop(open);
            s.changed(); // 같은 번호로 기다리던 요청을 깨운다
            Ok(out)
        }
        Err(b) => {
            // 거절한 입력은 고친 뒤 같은 번호로 다시 보낼 수 있다
            s.x("DELETE FROM capture_receipts WHERE rid=? AND reply IS NULL", [rid]);
            s.changed();
            Err(b)
        }
    }
}

fn seen(s: &Store, rid: &str, digest: &str, origin: &str) -> Result<Value, Bad> {
    let row = s.wait_for(WAIT, || match s.one("SELECT digest,reply,origin FROM capture_receipts WHERE rid=?", [rid]) {
        Some(r) if r.s("digest") == digest && r.s("origin") == origin && r.v("reply").is_null() => None,
        r => Some(r),
    });
    let Some(Some(r)) = row else {
        return bad(409, "앞서 보낸 결과를 확인하고 있어요. 잠시 뒤 목록을 확인해 주세요.");
    };
    if r.s("digest") != digest || r.os("origin").is_some_and(|a| a != origin) {
        return bad(409, "같은 보내기 번호로 다른 내용이 왔어요. 앞서 보낸 내용을 확인해 주세요.");
    }
    match r.json("reply") {
        Value::Null => bad(409, "접수 도중 연결이 끊겼어요. 대화나 맡긴 일에서 먼저 확인해 주세요."),
        v => Ok(v),
    }
}

/// 칸의 차례와 상관없는 지문. 첨부 내용은 지문으로 바꿔 넣어 큰 글을 다시 늘어놓지 않는다.
pub(crate) fn digest(body: &Map<String, Value>) -> String {
    let mut out = String::new();
    canon(&Value::Object(body.clone()), &mut out);
    sha256_hex(out.as_bytes())
}

fn canon(v: &Value, out: &mut String) {
    match v {
        Value::Object(m) => {
            let mut keys: Vec<&String> = m.keys().collect();
            keys.sort();
            out.push('{');
            for k in keys {
                out.push_str(&json!(k).to_string());
                out.push(':');
                match m[k].as_str().filter(|d| k == "data" && d.len() > 64) {
                    Some(data) => out.push_str(&sha256_hex(data.as_bytes())),
                    None => canon(&m[k], out),
                }
                out.push(',');
            }
            out.push('}');
        }
        Value::Array(a) => {
            out.push('[');
            for x in a {
                canon(x, out);
                out.push(',');
            }
            out.push(']');
        }
        v => out.push_str(&v.to_string()),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::cell::Cell;

    fn send(s: &Store, n: &Cell<i64>, body: Value) -> Result<Value, Bad> {
        run(s, body.as_object().unwrap(), || {
            n.set(n.get() + 1);
            if body["text"] == "" {
                return bad(400, "비었어요");
            }
            Ok(json!({"id": n.get()}))
        })
    }

    #[test]
    fn the_same_number_is_taken_once() {
        let s = crate::store::memory_store();
        start(&s);
        let n = Cell::new(0);
        let a = json!({"rid": "web-12345678", "text": "안녕"});
        assert_eq!(send(&s, &n, a.clone()).unwrap(), json!({"id": 1}));
        assert_eq!(send(&s, &n, json!({"text": "안녕", "rid": "web-12345678"})).unwrap(), json!({"id": 1}));
        assert_eq!(send(&s, &n, json!({"rid": "web-12345678", "text": "다른 말"})).unwrap_err().code, 409);
        assert_eq!(n.get(), 1);
        assert_eq!(send(&s, &n, json!({"rid": "짧", "text": "안녕"})).unwrap(), json!({"id": 2}));
    }

    #[test]
    fn a_refused_line_can_be_sent_again() {
        let s = crate::store::memory_store();
        start(&s);
        let n = Cell::new(0);
        let b = json!({"rid": "web-12345678", "text": ""});
        assert_eq!(send(&s, &n, b.clone()).unwrap_err().code, 400);
        assert_eq!(send(&s, &n, b).unwrap_err().code, 400);
        assert_eq!(n.get(), 2);
    }

    #[test]
    fn a_line_cut_by_a_restart_is_not_run_again() {
        let s = crate::store::memory_store();
        start(&s);
        s.x("INSERT INTO capture_receipts(rid,digest) VALUES('web-12345678',?)", [digest(json!({"rid": "web-12345678", "text": "안녕"}).as_object().unwrap())]);
        start(&s);
        let n = Cell::new(0);
        let b = send(&s, &n, json!({"rid": "web-12345678", "text": "안녕"})).unwrap_err();
        assert!(b.code == 409 && b.msg.contains("끊겼어요") && n.get() == 0);
    }
}
