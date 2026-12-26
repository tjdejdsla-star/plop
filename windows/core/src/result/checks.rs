//! "확인할 것:" 줄 → 내 차례의 확인 부탁(server/flow.py 의 add_checks).
//!   확인할 것: 부탁 한 문장 | 볼 것(찍어 둔 파일, 여럿이면 쉼표) | 어디서(앱 이름이나 주소) | 어떻게
//! 볼 것도 갈 곳도 없는 부탁은 내 차례로 올리지 않고 결과의 '더 알아둘 것'으로 보낸다. 눌러 볼 것이 없는 부탁은 치울 길이 없다.
use super::files;
use super::lines::{all, columns};
use super::plain::{has, one_line, rx, sub};
use super::show;
use crate::app::A;
use crate::conf;
use crate::store::{Finish, Row};
use crate::util::*;
use serde_json::{json, Value};

const MAX: usize = 2;
const SHOW_MAX: usize = 6;

rx!(NONE, r"^\s*(없음|없어요|없습니다|해당 없음|-|—)?\s*[.]?\s*$");
rx!(ASKING, r"(주세요|주실래요|봐요|보세요|돼요|되나요|할까요|볼까요|드려요)[.!?]?\s*$");
rx!(CHECK_WORD, r"\s*(을|를)?\s*(확인|점검|살펴보기|보기)\s*(하기|해 주세요|해주세요)?\s*$");
rx!(CHECKING, r"(확인|점검)\s*하기$");
rx!(ADDRESS, r"(?i)^(https?://\S+|[a-z][a-z0-9+.-]{1,20}://\S*)$");
rx!(HOST, r"(?i)^[a-z]+://(www\.)?");
rx!(COMMA, r"\s*[,،、]\s+|\s+·\s+|\s*;\s*");
rx!(ASK_TAIL, r"\s*(이|가|을|를)?\s*(마음에 드는지|괜찮은지|제대로 [^\s]+지|잘 [^\s]+지|맞는지|보이는지|나오는지|들리는지)\b.*$");

/// 확인 부탁 하나.
#[derive(Clone, Debug, PartialEq)]
pub struct Check {
    /// 목록에 쓸 짧은 이름
    pub name: String,
    /// 부탁 한 문장
    pub text: String,
    /// 볼 파일(자리, 설명)
    pub show: Vec<(String, String)>,
    /// {how, label, url?}
    pub place: Value,
}

impl Check {
    /// 볼 것이나 갈 곳이 있나.
    fn is_real(&self) -> bool {
        !self.show.is_empty() || !self.place.is_null()
    }
}

/// 글의 확인할 것. 앞은 내 차례로 올릴 것, 뒤는 '더 알아둘 것'으로 보낼 문장.
pub fn read(text: &str) -> (Vec<Check>, Vec<String>) {
    let list: Vec<Check> = all(text, r"확인할\s*것").iter().take(MAX).filter_map(|s| parse_line(s)).collect();
    let (real, rest): (Vec<Check>, Vec<Check>) = list.into_iter().partition(Check::is_real);
    (real, rest.into_iter().map(|c| c.text).collect())
}

fn parse_line(line: &str) -> Option<Check> {
    let [what, look, place, how] = columns::<4>(line).map(|c| if has(&NONE, &c) { String::new() } else { c });
    let what = head(&one_line(&what, false), 200);
    // 두 칸으로 적은 꼴(이름 | 무엇을 보면 되는지)
    let (look, how) = if line.matches('|').count() < 2 { (String::new(), look) } else { (look, how) };
    let text = ask(&what);
    (!text.is_empty()).then(|| Check { name: short_name(&text), show: files_in(&look), place: place_of(&place, &how), text })
}

/// 부탁하는 한 문장으로. 이미 부탁 꼴이면 그대로, "○○ 확인" 같은 제목 꼴이면 바꾼다.
fn ask(what: &str) -> String {
    if has(&ASKING, what) {
        return if what.ends_with(['.', '?', '!']) { what.into() } else { format!("{what}.") };
    }
    const SAY: [(&str, &str); 7] = [
        ("들어 보기", "들어 봐 주세요."),
        ("보기", "봐 주세요."),
        ("고르기", "골라 주세요."),
        ("듣기", "들어 주세요."),
        ("켜기", "켜 주세요."),
        ("해 보기", "해 봐 주세요."),
        ("하기", "해 주세요."),
    ];
    let what = what.trim_matches([' ', ',', '.']);
    if !has(&CHECKING, what) {
        if let Some((stem, say)) = SAY.iter().find_map(|(end, say)| Some((what.strip_suffix(end).filter(|s| !s.is_empty())?, say))) {
            return format!("{stem}{say}");
        }
    }
    match sub(&CHECK_WORD, what, |_| String::new()).trim_matches([' ', ',', '.']) {
        "" => String::new(),
        base => format!("{base}{} 괜찮은지 봐 주세요.", if jong(base) { "이" } else { "가" }),
    }
}

/// 부탁 문장에서 이름만(20자 안팎).
fn short_name(text: &str) -> String {
    let s = sub(&ASK_TAIL, text, |_| String::new());
    match s.trim_end_matches(['.', '!', '?', ' ']) {
        "" => cut(text, 24),
        s => cut(s, 24),
    }
}

fn files_in(cell: &str) -> Vec<(String, String)> {
    let one = |raw: &str| {
        let (place, note) = raw.split_once('(').unwrap_or((raw, ""));
        let found = files::seen(&files::unwrap(place))?;
        Some((files::relative(&found.path), head(&one_line(note.trim_end_matches(')'), false), 40)))
    };
    COMMA.split(cell).flatten().filter_map(one).take(SHOW_MAX).collect()
}

/// 어디서 어떻게 → {how, label, url?}. 주소를 모르면 단추 없이 말만 보인다.
fn place_of(place: &str, how: &str) -> Value {
    let (place, how) = (head(place, 80), head(&one_line(how, false), 240));
    if place.is_empty() && how.is_empty() {
        return Value::Null;
    }
    let mut out = json!({"how": if how.is_empty() { format!("{place}에서 봐 주세요.") } else { how }});
    let cfg = conf::get();
    let known = || cfg["flow"]["where_urls"].as_object()?.iter().find(|(k, _)| !k.is_empty() && place.contains(k.as_str())).map(|(_, v)| st(v).to_string());
    let is_address = has(&ADDRESS, &place);
    if let Some(url) = if is_address { Some(place.clone()) } else { known() } {
        let host = sub(&HOST, &url, |_| String::new());
        let name = if is_address { host.split('/').next().unwrap_or("").to_string() } else { place.clone() };
        out["url"] = json!(url);
        out["label"] = json!(if name.is_empty() { "열기".into() } else { format!("{name} 열기") });
    } else if !place.is_empty() {
        out["label"] = json!(format!("{} 열기", one_line(&place, false)));
    }
    out
}

/// 일이 끝난 뒤: 확인할 것을 내 차례에 볼 것·갈 곳과 함께 적는다. 앞 차례가 남긴 부탁은 지나간 것이라 거둔다.
pub fn finished(app: &A, j: &Row, f: &Finish) {
    let (s, id) = (&app.store, j.i("id"));
    if j.b("parent") || ["review", "quick"].contains(&j.s("kind")) {
        return;
    }
    let text = f.text.as_deref().unwrap_or("");
    let (list, _) = read(text);
    if list.is_empty() {
        return;
    }
    // 일 돌리는 쪽이 이름만 먼저 적어 두었으면(Digest.mine) 그 줄에 채운다
    let mut open = s.q("SELECT id,title FROM mine WHERE status='open' AND kind='check' AND job_id=? ORDER BY id DESC", [id]);
    for c in list {
        let shown = attach(app, id, &c.show);
        let made = open.iter().position(|m| m.s("title") == c.name).map(|i| open.remove(i).i("id"));
        let mid = made.unwrap_or_else(|| s.add_mine(&c.name, Some(j.s("title")), Some(id), None));
        let detail = json!({"text": c.text, "show": shown, "where": c.place});
        s.x("UPDATE mine SET kind='check', note=?, detail=? WHERE id=?", (st(&c.place["how"]), detail.to_string(), mid));
    }
    for old in open {
        s.x("UPDATE mine SET status='dropped', done_at=? WHERE id=?", (now(), old.i("id")));
    }
    s.changed();
}

/// 볼 파일을 보고의 보여 줄 것에 넣고(그래야 /done/N/show/M 으로 열린다) 화면에 보일 칸으로.
fn attach(app: &A, id: i64, list: &[(String, String)]) -> Vec<Value> {
    let Some(mut rep) = app.store.job(id).map(|j| j.json("report")).filter(|_| !list.is_empty()) else { return vec![] };
    if !rep.is_object() {
        rep = json!({});
    }
    let mut have = rep["show_files"].as_array().cloned().unwrap_or_default();
    let mut out = vec![];
    for (place, note) in list {
        let n = have.iter().position(|x| x["path"] == place.as_str()).unwrap_or_else(|| {
            have.push(json!({"path": place, "caption": note}));
            have.len() - 1
        });
        if let Some(f) = files::seen(place) {
            out.push(show::item(&f, &format!("/done/{id}/show/{n}"), note));
        }
    }
    rep["show_files"] = json!(have);
    app.store.update_job_quiet(id, json!({"report": rep}));
    out
}

#[cfg(test)]
mod tests {
    use super::super::files::tests::room;
    use super::*;
    use crate::store::NewJob;

    const LINE: &str = "요약: 색을 바꿨어요.\n확인할 것: 새 색이 마음에 드는지 봐 주세요. | 작업실/drafts/a.png (첫 화면), 없는.png | https://www.shop.kr/x | 첫 화면을 열어 색을 보세요";

    #[test]
    fn a_request_is_read_from_its_line() {
        let work = room();
        image::RgbImage::new(4, 4).save(work.join("작업실/drafts/a.png")).unwrap();
        let (list, rest) = read(LINE);
        assert_eq!(rest.len(), 0);
        assert_eq!((list[0].name.as_str(), list[0].text.as_str()), ("새 색", "새 색이 마음에 드는지 봐 주세요."));
        assert_eq!(list[0].show, vec![("작업실/drafts/a.png".to_string(), "첫 화면".to_string())]);
        assert_eq!(list[0].place, json!({"how": "첫 화면을 열어 색을 보세요", "url": "https://www.shop.kr/x", "label": "shop.kr 열기"}));
    }

    #[test]
    fn a_request_with_nothing_to_see_is_only_told() {
        let _work = room();
        assert_eq!(read("확인할 것: 소리 듣기 | 없음 | 없음 | 없음"), (vec![], vec!["소리 들어 주세요.".to_string()]));
        assert_eq!(read("확인할 것: 새 화면 확인 | 설정에서 열어 보세요").0[0].text, "새 화면이 괜찮은지 봐 주세요.");
        assert_eq!(read("확인할 것: 없음"), (vec![], vec![]));
    }

    #[test]
    fn the_newest_request_replaces_the_old_one() {
        let work = room();
        let app = work.app();
        image::RgbImage::new(4, 4).save(work.join("작업실/drafts/a.png")).unwrap();
        let id = app.store.add_job(NewJob { title: "색 바꾸기".into(), status: "done".into(), ..Default::default() });
        let old = app.store.add_mine("옛 부탁", None, Some(id), None);
        let named = app.store.add_mine("새 색", None, Some(id), None);
        app.store.x("UPDATE mine SET kind='check'", []);
        finished(&app, &app.store.job(id).unwrap(), &Finish { text: Some(LINE.into()), ..Default::default() });
        let row = |i: i64| app.store.one("SELECT * FROM mine WHERE id=?", [i]).unwrap();
        assert_eq!((row(old).s("status"), row(named).s("status")), ("dropped", "open"));
        assert_eq!(app.store.n("SELECT COUNT(*) FROM mine", []), 2);
        assert_eq!(
            row(named).json("detail")["show"][0],
            json!({"kind": "image", "url": format!("/done/{id}/show/0"), "name": "a.png", "caption": "첫 화면", "ratio": 1.0})
        );
        assert_eq!(app.store.job(id).unwrap().json("report")["show_files"][0]["path"], "작업실/drafts/a.png");
    }
}
