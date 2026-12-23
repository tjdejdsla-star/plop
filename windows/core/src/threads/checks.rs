//! 일이 남긴 확인 부탁(server/flow.py add_checks): 마지막 답의 "확인할 것:" 줄을 그 스레드의 내 차례로 올린다.
//!
//! 한 줄은 "무엇을 | 볼 것 | 어디서 | 어떻게" 이고, 예전 두 칸("이름 | 어디서 무엇을 보면 되는지")도 받는다.
//! 볼 것도 갈 곳도 없는 부탁은 사람을 부르지 않고 결과의 '더 알아둘 것'으로 둔다.
use super::need::{ask_sentence, make_where};
use super::show;
use super::text::{plain, report, rx};
use crate::store::{Row, Store};
use crate::util::*;
use serde_json::{json, Value};

/// 한 번에 부탁하는 것은 둘까지
const MOST: usize = 2;
const SHOW_MAX: usize = 6;
const NAME_MAX: usize = 24;

rx!(LINE, r"(?m)^\s*확인할 것\s*[:：]\s*(.+)$");
rx!(NONE, r"^\s*(없음|없어요|없습니다|해당 없음|-|—)?\s*[.]?\s*$");
rx!(FILES, r"\s*[,،、]\s+|\s+·\s+|\s*;\s*");
rx!(TAIL, r"\s*(이|가|을|를)?\s*(마음에 드는지|괜찮은지|제대로 [^\s]+지|잘 [^\s]+지|맞는지|보이는지|나오는지|들리는지)(\s.*)?$");

/// 부탁 하나: 목록에 쓸 이름과 카드에 보일 것.
struct Check {
    name: String,
    note: String,
    detail: Value,
}

fn cell<'a>(cells: &[&'a str], i: usize) -> &'a str {
    cells.get(i).map(|c| c.trim()).filter(|c| !NONE.is_match(c)).unwrap_or("")
}

/// 부탁 문장을 목록에 쓸 짧은 이름으로.
fn short_name(text: &str) -> String {
    let s = plain(text, Some(200));
    let s = plain(TAIL.replace(&s, "").trim_end_matches(['.', '!', '?']), Some(NAME_MAX));
    if s.is_empty() {
        plain(text, Some(NAME_MAX))
    } else {
        s
    }
}

/// 보고(jobs.report)에 더 알아둘 말을 붙인다.
fn tell_later(rep: &mut Value, say: String) {
    let known = rep["more"].as_array().is_some_and(|m| m.iter().any(|x| x == say.as_str()));
    if !known && !say.is_empty() {
        match rep["more"].as_array_mut() {
            Some(more) => more.push(json!(say)),
            None => rep["more"] = json!([say]),
        }
    }
}

/// '볼 것' 칸의 파일들을 보고에 붙이고, 카드에서 열 수 있는 꼴로 준다. path 는 나중에 자리 번호를 다시 찾는 데 쓴다.
fn shown(job: i64, rep: &mut Value, files: &str) -> Vec<Value> {
    let mut out = vec![];
    for one in FILES.split(files).filter(|f| !f.trim().is_empty()) {
        let (path, caption) = one.split_once('(').unwrap_or((one, ""));
        let path = path.trim().trim_matches(['`', '"', '\'']).trim_start_matches("./");
        let caption = plain(caption.trim_end_matches(')'), Some(40));
        if let Some(mut it) = show::add(job, rep, path, &caption) {
            it["path"] = json!(path);
            out.push(it);
        }
    }
    out.truncate(SHOW_MAX);
    out
}

fn read(job: i64, rep: &mut Value, line: &str) -> Option<Check> {
    let cells: Vec<&str> = line.trim().split('|').collect();
    let what = plain(cell(&cells, 0), Some(200));
    if what.is_empty() {
        return None;
    }
    let made = if cells.len() >= 3 {
        let say = ask_sentence(&what, "");
        let (show, place) = (shown(job, rep, cell(&cells, 1)), make_where(cell(&cells, 2), cell(&cells, 3)));
        let empty = show.is_empty() && place.is_null();
        let check = Check { name: short_name(&say), note: st(&place["how"]).into(), detail: json!({"text": say, "show": show, "where": place}) };
        (!empty).then_some(check).ok_or(say)
    } else {
        let (name, note) = (plain(&what, Some(40)), plain(cell(&cells, 1), Some(200)));
        let say = ask_sentence("", &name);
        match note.is_empty() {
            true => Err(say),
            false => Ok(Check { detail: json!({"text": say, "show": [], "where": {"how": note}}), name, note }),
        }
    };
    made.map_err(|say| tell_later(rep, say)).ok()
}

/// 끝난 일의 글에서 확인할 것을 찾아 올린다. 같은 일의 앞선 부탁은 지나간 것이다.
pub fn add(s: &Store, j: &Row, text: &str) {
    let lines: Vec<&str> = LINE.captures_iter(text).filter_map(|c| c.get(1)).map(|m| m.as_str()).take(MOST).collect();
    if lines.is_empty() {
        return;
    }
    let id = j.i("id");
    let since = j.of("started").unwrap_or(j.f("created"));
    s.x("UPDATE mine SET status='dropped', done_at=? WHERE status='open' AND kind='check' AND job_id=? AND created<?", (now(), id, since));
    let was = report(j);
    let mut rep = was.clone();
    let checks: Vec<Check> = lines.iter().filter_map(|l| read(id, &mut rep, l)).collect();
    if rep != was {
        s.update_job_quiet(id, json!({"report": rep}));
    }
    for c in checks {
        let mine = s.add_mine(&c.name, Some(j.s("title")), Some(id), Some(&c.note));
        s.x("UPDATE mine SET kind='check', detail=? WHERE id=?", (c.detail.to_string(), mine));
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::store::memory_store;

    fn done(s: &Store) -> Row {
        let id = s.ins("INSERT INTO jobs(title,raw,status,created,started,plan,notes) VALUES('표지','표지','done',1,2,'[]','[]')", []);
        s.job(id).unwrap()
    }

    #[test]
    fn a_place_to_look_becomes_my_turn() {
        let s = memory_store();
        let j = done(&s);
        add(&s, &j, "요약: 했어요.\n확인할 것: 새 표지가 괜찮은지 봐 주세요 | 없음 | https://shop.kr/a | 첫 화면을 봐 주세요\n");
        let m = s.one("SELECT * FROM mine", []).unwrap();
        assert_eq!((m.s("kind"), m.s("title"), m.s("note")), ("check", "새 표지", "첫 화면을 봐 주세요"));
        assert_eq!(m.json("detail")["where"]["url"], "https://shop.kr/a");
    }

    #[test]
    fn nothing_to_see_is_kept_with_the_result() {
        let s = memory_store();
        let j = done(&s);
        add(&s, &j, "확인할 것: 새 색이 괜찮은지 봐 주세요 | 없음 | 없음 | 없음");
        assert_eq!(s.n("SELECT COUNT(*) FROM mine", []), 0);
        assert_eq!(report(&s.job(j.i("id")).unwrap())["more"][0], "새 색이 괜찮은지 봐 주세요.");
    }

    #[test]
    fn a_newer_request_replaces_the_older_one() {
        let s = memory_store();
        let j = done(&s);
        let old = s.add_mine("옛 부탁", None, Some(j.i("id")), None);
        s.x("UPDATE mine SET kind='check', created=1 WHERE id=?", [old]);
        add(&s, &j, "확인할 것: 새 화면 | 설정 창에서 봐 주세요");
        let rows = s.q("SELECT status FROM mine ORDER BY id", []);
        assert_eq!(rows.iter().map(|r| r.s("status")).collect::<Vec<_>>(), ["dropped", "open"]);
    }
}
