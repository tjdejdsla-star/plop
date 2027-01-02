//! 받아 둔 말을 묶고 차례를 매기는 셈. 같은 링크나 앞 말을 가리키는 말은 한 묶음이 되고, 때가 걸린 말이 먼저다.
use super::super::ATT_MARK;
use crate::prelude::*;
use regex::Regex;
use std::collections::HashSet;
use std::sync::LazyLock;

/// 뒤 말이 앞 말을 가리키면 같은 묶음으로 보는 간격(초).
const NEAR: f64 = 600.0;

macro_rules! rx {
    ($($name:ident = $pat:expr;)*) => { $(static $name: LazyLock<Regex> = LazyLock::new(|| Regex::new($pat).unwrap());)* };
}

rx! {
    LINK = r#"(?i)https?://[^\s<>"']+"#;
    VIDEO = r"(?i)youtu\.?be";
    POINT = r"(이|그|저|위|위에|위의|아까|방금|앞에|앞의)\s*(영상|링크|주소|글|사이트|페이지|사진|그림|자료|파일|내용|거|것)|이거|그거|요거|방금\s*보낸|아까\s*보낸|앞에\s*보낸";
    FOLLOW = r"^\s*(아니|아냐|아님|취소|그거\s*말고|말고|대신|추가로|그리고|참고로|덧붙여|아\s|아,)";
    URGENT = r"마감|기한|예약|일정|캘린더|알람|리마인더|급해|급한|급하게|서둘러|빨리|당장|지금\s*바로|오늘|내일|모레|\d+\s*시\s*(\d+\s*분\s*)?(까지|전에|에)|\d+\s*(분|시간)\s*(뒤|후)";
    BIG = r"만들어|만들기|만들자|고쳐|고치|수정해|구현|개발|기획|설계|개선|바꿔|작성해|디자인|추가해|넣어\s*줘|빌드|보고서|기획서|코드";
    AFTER = r"(\d+)\s*(분|시간)\s*(뒤|후)";
}

/// 먼저 보낼 것부터.
pub(super) const URGENT_TIER: i64 = 1;
const SHORT_TIER: i64 = 2;
const LINK_TIER: i64 = 3;
const BIG_TIER: i64 = 4;

fn body(text: &str) -> &str {
    text.split(ATT_MARK).next().unwrap_or("")
}

fn unlinked(text: &str) -> String {
    LINK.replace_all(body(text), " ").into_owned()
}

/// 글에 든 링크. 유튜브의 v= 말고는 꼬리(?si=… 같은 것)를 떼어 같은 주소가 같아지게 한다.
fn links(text: &str) -> HashSet<String> {
    let clean = |u: &str| {
        let u = u.trim_end_matches(['.', ',', ')', ']', '}', '>', '…', '!', '?']).split('#').next().unwrap_or("");
        let (base, query) = u.split_once('?').unwrap_or((u, ""));
        let keep = query.split('&').find(|p| p.starts_with("v=")).map(|p| format!("?{p}")).unwrap_or_default();
        format!("{}{keep}", base.trim_end_matches('/')).to_lowercase().replace("://www.", "://")
    };
    LINK.find_iter(body(text)).map(|m| clean(m.as_str())).collect()
}

/// 새 말이 붙을 묶음: 같은 링크를 다시 보냈거나, 바로 앞 말을 가리키거나 이어서 하는 말.
pub(super) fn group_for(waiting: &[Row], text: &str, wrote: f64) -> Option<i64> {
    let mine = links(text);
    if let Some(r) = waiting.iter().find(|r| !mine.is_disjoint(&links(r.s("text")))) {
        return Some(r.i("grp"));
    }
    let last = waiting.iter().max_by(|a, b| a.f("wrote").total_cmp(&b.f("wrote")).then(a.i("id").cmp(&b.i("id"))))?;
    if (wrote - last.f("wrote")).abs() > NEAR {
        return None;
    }
    // "이 영상"은 가리킬 링크나 첨부가 그 묶음에 있을 때만
    let shown = |r: &&Row| r.i("grp") == last.i("grp") && (LINK.is_match(body(r.s("text"))) || r.s("text").contains(ATT_MARK));
    let joins = FOLLOW.is_match(body(text)) || (POINT.is_match(body(text)) && waiting.iter().any(|r| shown(&r)));
    joins.then(|| last.i("grp"))
}

/// 보내야 할 한 묶음.
#[derive(Debug, Default)]
pub(super) struct Group {
    pub id: i64,
    pub rows: Vec<Row>,
    pub tier: i64,
}

impl Group {
    /// 대화 AI 에게 보낼 글. 여럿이면 글은 한 덩어리로(나누기가 다시 가르지 않게), 첨부는 끝에 모은다.
    pub fn text(&self) -> String {
        if let [one] = &self.rows[..] {
            return one.s("text").into();
        }
        let (mut said, mut files) = (vec![], vec![]);
        for r in &self.rows {
            let (b, f) = r.s("text").split_once(ATT_MARK).unwrap_or((r.s("text"), ""));
            said.extend(Some(b.trim()).filter(|b| !b.is_empty()));
            files.extend(Some(f.trim()).filter(|f| !f.is_empty()));
        }
        let files = if files.is_empty() { String::new() } else { format!("{ATT_MARK}{}", files.join("\n")) };
        format!("{}{files}", said.join(" "))
    }

    pub fn title(&self, at: f64) -> String {
        let n = if self.rows.len() > 1 { 24 } else { 34 };
        let names: Vec<String> = self.rows.iter().take(2).map(|r| format!("「{}」", brief(r.s("text"), n))).collect();
        let days = ((at - self.rows[0].f("wrote")) / 86400.0) as i64;
        let ago = if days >= 1 { format!(" ({days}일 전)") } else { String::new() };
        let many = if self.rows.len() > 1 { format!(" (메시지 {}개를 하나로 묶음)", self.rows.len()) } else { String::new() };
        format!("{}{ago}{many}", names.join(" + "))
    }

    fn pin(&self) -> i64 {
        self.rows.iter().map(|r| r.i("pin")).max().unwrap_or(0)
    }
}

/// 묶음마다 모아 보낼 차례대로: 사람이 앞으로 뺀 것, 때가 걸린 것, 짧은 물음, 링크와 자료, 큰 일. 같으면 먼저 쓴 말부터.
pub(super) fn groups(rows: Vec<Row>) -> Vec<Group> {
    let mut out: Vec<Group> = vec![];
    for r in rows {
        let id = r.i("grp");
        match out.iter_mut().find(|g| g.id == id) {
            Some(g) => g.rows.push(r),
            None => out.push(Group { id, rows: vec![r], tier: 0 }),
        }
    }
    for g in &mut out {
        g.tier = tier(&g.text());
    }
    out.sort_by(|a, b| b.pin().cmp(&a.pin()).then(a.tier.cmp(&b.tier)).then(a.rows[0].f("wrote").total_cmp(&b.rows[0].f("wrote"))));
    out
}

fn tier(text: &str) -> i64 {
    let words = unlinked(text);
    match () {
        _ if URGENT.is_match(&words) => URGENT_TIER,
        _ if BIG.is_match(&words) => BIG_TIER,
        _ if LINK.is_match(body(text)) || text.contains(ATT_MARK) => LINK_TIER,
        _ => SHORT_TIER,
    }
}

/// "10분 뒤 알려 줘"처럼 말한 때가 이미 지났으면 그때.
pub(super) fn missed(r: &Row, at: f64) -> Option<f64> {
    let words = unlinked(r.s("text"));
    let m = AFTER.captures(&words)?;
    let unit = if &m[2] == "분" { 60.0 } else { 3600.0 };
    let due = r.f("wrote") + m[1].parse::<f64>().ok()? * unit;
    (due < at).then_some(due)
}

/// 이미 나온 링크만 다시 보낸 말인가. 아니면 그 링크를 seen 에 더한다.
pub(super) fn again(r: &Row, seen: &mut HashSet<String>) -> bool {
    let mine = links(r.s("text"));
    let again = !mine.is_empty() && mine.is_subset(seen) && unlinked(r.s("text")).trim().is_empty();
    seen.extend(mine);
    again
}

/// 목록에 보일 짧은 이름.
pub(super) fn brief(text: &str, n: usize) -> String {
    let named = LINK.replace_all(body(text), |m: &regex::Captures| if VIDEO.is_match(&m[0]) { " 유튜브 링크 " } else { " 링크 " });
    let one = one_line(&named);
    if one.is_empty() {
        "첨부".into()
    } else {
        cut(&one, n)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn row(id: i64, grp: i64, wrote: f64, text: &str) -> Row {
        let mut r = Row::default();
        r.set("id", id);
        r.set("grp", grp);
        r.set("wrote", wrote);
        r.set("text", text);
        r
    }

    #[test]
    fn words_about_a_waiting_link_join_it() {
        let w = [row(1, 1, 100.0, "https://www.youtube.com/watch?v=abc&si=1"), row(2, 2, 200.0, "https://youtu.be/xyz?si=9")];
        assert_eq!(group_for(&w, "이 영상 세 줄로 요약해 줘", 230.0), Some(2));
        assert_eq!(group_for(&w, "https://youtube.com/watch?v=abc", 5000.0), Some(1), "같은 링크는 언제든");
        assert_eq!(group_for(&w, "이 영상 요약해 줘", 5000.0), None, "한참 뒤의 말은 따로");
        assert_eq!(group_for(&w, "오늘 저녁 뭐 먹지?", 230.0), None);
        assert_eq!(group_for(&[row(1, 1, 100.0, "저녁 메뉴 골라 줘")], "그거 말고 점심으로", 130.0), Some(1));
        assert_eq!(group_for(&[row(1, 1, 100.0, "저녁 메뉴 골라 줘")], "이 영상 봐 줘", 130.0), None, "가리킬 것이 없으면 따로");
    }

    #[test]
    fn urgent_words_go_first_and_a_group_is_sent_as_one() {
        let g = groups(vec![
            row(1, 1, 1.0, "앱 화면 만들어 줘"),
            row(2, 2, 2.0, "https://a.kr/x"),
            row(3, 2, 3.0, &format!("이 링크 요약{ATT_MARK}- 사진: 1.png")),
            row(4, 4, 4.0, "내일 회의 준비물 알려 줘"),
            row(5, 5, 5.0, "고래는 왜 물을 뿜어?"),
        ]);
        assert_eq!(g.iter().map(|g| g.id).collect::<Vec<_>>(), [4, 5, 2, 1]);
        assert_eq!(g[2].text(), format!("https://a.kr/x 이 링크 요약{ATT_MARK}- 사진: 1.png"));
        assert_eq!(g[2].title(10.0), "「링크」 + 「이 링크 요약」 (메시지 2개를 하나로 묶음)");
    }

    #[test]
    fn a_time_that_passed_and_the_same_link_are_left_out() {
        assert_eq!(missed(&row(1, 1, 0.0, "10분 뒤 알려 줘"), 700.0), Some(600.0));
        assert_eq!(missed(&row(1, 1, 0.0, "2시간 뒤 알려 줘"), 700.0), None);
        let mut seen = HashSet::new();
        assert!(!again(&row(1, 1, 0.0, "https://a.kr/x 요약해 줘"), &mut seen));
        assert!(again(&row(2, 1, 0.0, "https://a.kr/x?utm=1"), &mut seen));
        assert!(!again(&row(3, 1, 0.0, "https://a.kr/x 영어로"), &mut seen));
    }
}
