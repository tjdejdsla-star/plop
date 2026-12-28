//! 네 칸과 지난 것. 찾아온 것은 이레 동안 두고, 저장한 것과 적용한 것은 이레 동안 손대지 않으면 지난 것으로 넘긴다.
use super::item::{date, day_name, norm, touched, Desk};
use super::{art, suggest};
use crate::memo::{self, State};
use crate::prelude::*;
use crate::suggest::shelf::{status, thrown, BIN, FRESH};
use std::collections::HashSet;

const WEEK: f64 = 7.0 * 86400.0;
/// 지난 것과 휴지통에 한 번에 보이는 수
const MOST: usize = 200;

pub fn page(app: &A) -> Value {
    let desk = Desk::new(app);
    let found = found(&desk);
    let (mut kept, mut installed, mut old, mut old_installed) = (vec![], vec![], vec![], vec![]);
    for m in &desk.memos {
        // 맡긴 것은 도구든 글이든 모두 '적용한 것'에 둔다
        let (mut d, applied) = (desk.memo(m), memo::unfolded(m) == State::Applied);
        let at = if applied { used(&desk, m, &mut d) } else { touched(m) };
        let busy = ["read", "ask", "run", "remind"].contains(&st(&d["state"]));
        let past = State::of(m) == State::Folded || (!busy && now() - at > WEEK);
        d["at"] = json!(at);
        // 여쭤보는 것이 먼저 보이게 따로 묶는다
        d["day"] = json!(if past {
            fmt("%-m월", at)
        } else if d["turn"] == true {
            "답해 주세요".into()
        } else {
            day_name(at).to_string()
        });
        match (applied, past) {
            (false, false) => kept.push(d),
            (false, true) => old.push(d),
            (true, false) => installed.push(d),
            (true, true) => old_installed.push(d),
        }
    }
    for list in [&mut kept, &mut installed, &mut old, &mut old_installed] {
        list.sort_by(|a, b| (b["turn"] == true).cmp(&(a["turn"] == true)).then(num(&b["at"]).total_cmp(&num(&a["at"]))));
        list.truncate(MOST);
    }
    let n = |list: &[Value], k: &str, v: Value| list.iter().filter(|d| d[k] == v).count();
    let counts = json!({"new": n(&found, "new", json!(true)), "ask": n(&kept, "turn", json!(true)), "run": n(&installed, "state", json!("run"))});
    let info = suggest::info(app);
    json!({"on": info["on"], "at": info["at"], "busy": info["busy"], "last": info["last"], "art": art::name(&app.store), "found": found, "kept": kept,
        "installed": installed, "past": {"kept": old, "installed": old_installed}, "bin": bin(&desk), "counts": counts})
}

/// 새로 찾은 것과, 그 가운데 담은 것. 담아도 자리는 그대로라 넘겨 보다 되돌아와도 있던 곳에 있다.
fn found(desk: &Desk) -> Vec<Value> {
    let mut all: Vec<&Value> = desk.shelf.items().iter().filter(|i| ["new", "kept"].contains(&status(i)) && now() - num(&i["at"]) <= FRESH).collect();
    all.sort_by_key(|i| (-midnight(num(&i["at"])) as i64, int(&i["id"])));
    all.into_iter().map(|i| desk.found(i)).collect()
}

/// 적용한 것을 마지막으로 쓴 때. 도구가 아니거나, 그 이름이 나온 뒷일이 없으면 적용한 때다.
fn used(desk: &Desk, m: &Row, d: &mut Value) -> f64 {
    let (set, name) = (touched(m), st(&d["tool"]).to_string());
    let own: HashSet<i64> = m.json("applied")["jobs"].as_array().into_iter().flatten().map(int).collect();
    let like = format!("%{}%", name.replace(['%', '_'], ""));
    // 너무 짧은 이름은 다른 말 속에도 있다
    let sql = "SELECT id, created FROM jobs WHERE created>? AND raw LIKE ? ORDER BY created DESC LIMIT 4";
    let jobs = if name.chars().count() < 4 { vec![] } else { desk.s.q(sql, (set, like)) };
    let last = jobs.iter().find(|j| !own.contains(&j.i("id"))).map(|j| j.f("created"));
    d["used"] = json!(last.map_or(format!("{} 적용", date(set)), |at| format!("{} 사용", date(at))));
    last.unwrap_or(set)
}

/// 휴지통. 담았다가 버린 것은 찾아온 것과 메모 양쪽에 있어 하나로 보인다.
fn bin(desk: &Desk) -> Vec<Value> {
    let left = |at: f64| ((BIN - (now() - at)) / 86400.0).ceil().max(0.0) as i64;
    let thrown_memos = desk.s.q("SELECT id, row, deleted_at FROM trash_memos ORDER BY deleted_at DESC LIMIT 200", []);
    let mut seen = HashSet::new();
    let mut out: Vec<Value> = vec![];
    for i in desk.shelf.items().iter().filter(|i| status(i) == "hidden") {
        let mut d = desk.found(i);
        d["at"] = json!(thrown(i));
        d["from"] = json!(if i["was"] == "kept" { "저장한 것" } else { "찾아온 것" });
        seen.insert(st(&i["key"]).to_string());
        out.push(d);
    }
    for t in &thrown_memos {
        let m = Row(t.json("row").as_object().cloned().unwrap_or_default());
        if m.b("url") && seen.contains(&norm(m.s("url"))) {
            continue;
        }
        let mut d = desk.memo(&m);
        d["key"] = json!(format!("m{}", t.i("id")));
        d["at"] = json!(t.f("deleted_at"));
        d["from"] = json!(if memo::unfolded(&m) == State::Applied { "적용한 것" } else { "저장한 것" });
        out.push(d);
    }
    for d in &mut out {
        let at = num(&d["at"]);
        d["left"] = json!(left(at));
        d["when"] = json!(date(at));
    }
    out.sort_by(|a, b| num(&b["at"]).total_cmp(&num(&a["at"])));
    out.truncate(MOST);
    out
}
