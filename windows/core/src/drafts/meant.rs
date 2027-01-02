//! 스레드에서 고르기를 기다리는 시안과 그 시안을 두고 한 말.
//! 시안 뒤에 다른 일이 끝났어도 이 말은 시안을 낸 일로 간다. 대화 AI 는 번호로 짚고, 짚지 않은 말은 낱말로 가린다.
use super::{busy, pick, want, Rec, PICK_TITLE};
use crate::prelude::*;
use crate::talk::ATT_MARK;
use regex::Regex;
use std::sync::LazyLock;

/// 시안을 가리키는 말. "다시안 나와"나 "2시안에"는 아니다.
static DRAFT: LazyLock<Regex> = LazyLock::new(|| {
    Regex::new(r"(?i)(?:^|[^가-힣0-9]|이전|지난|이번|아까|방금|기존|처음|전체|새|앞|이|그|저|포스터|로고|배너|표지|디자인|화면)시안|\bdrafts?\b").unwrap()
});
/// 무엇의 시안인지 댄 말("로고 시안")
static OF: LazyLock<Regex> =
    LazyLock::new(|| Regex::new(r"(로고|포스터|배너|썸네일|표지|아이콘|캐릭터|일러스트|명함|초대장|현수막|전단|테마|팔레트)\s*(?:의\s*)?시안").unwrap());
/// 시안을 새로 내 달라는 말("로고 시안도 만들어 줘")
static NEW: LazyLock<Regex> = LazyLock::new(|| {
    Regex::new(
        r"시안\s*(?:을|도|은|으로|이|좀)?\s*(?:(?:[0-9]+|한|두|세|네|다섯|여러|몇)\s*(?:개|가지|장|종|안)\s*(?:만|로|를|을)?\s*)?(?:만들|그려|보여|내\s*줘|부탁|준비|제안|뽑)",
    )
    .unwrap()
});
static AGAIN: LazyLock<Regex> = LazyLock::new(|| Regex::new(r"다시|또|새로|다른|새\s*시안").unwrap());
/// "1번으로 하되 더 다듬자"처럼 번호만 짚고 이어서 수정하는 말. "1번 줄"은 해당하지 않는다.
static NUMBER: LazyLock<Regex> =
    LazyLock::new(|| Regex::new(r"^\s*([1-9]\d?)\s*번(?:째)?\s*(?:으?로|을|만)\s*(?:하되|하고|해서|해|다듬|고쳐|수정|바꿔|더)").unwrap());
/// 시안은 두고 다른 것을 하라는 말
static ASIDE: LazyLock<Regex> = LazyLock::new(|| {
    Regex::new(r"시안(?:들)?\s*(?:은|는|을|이|가)?\s*(?:말고|빼고|그대로\s*(?:두|놔|놓)|놔\s*두|됐고|아니(?:라|고))|시안\s*(?:을\s*)?고(?:르는|를)|시안\s*고르기\s*(?:화면|카드|창|단추|버튼)").unwrap()
});
/// 이 시안 대신 다른 시안을 내라는 말
static INSTEAD: LazyLock<Regex> =
    LazyLock::new(|| Regex::new(r"시안(?:들)?\s*(?:은|을|이)?\s*(?:말고|빼고|아니라)\s*(?:아예\s*|전혀\s*|좀\s*)?(?:다른|새)").unwrap());
/// 시안을 본으로 삼아 다른 것을 하라는 말
static LIKE: LazyLock<Regex> =
    LazyLock::new(|| Regex::new(r"시안\s*(?:처럼|같이|대로|에\s*맞|[과와]\s*(?:같|똑같|비슷)|을?\s*(?:보고|참고|바탕|토대))").unwrap());

/// 이 스레드에서 고르기를 기다리는 시안. 먼저 낸 것부터.
fn waiting(s: &Store, thread: i64) -> Vec<(Row, Rec)> {
    let jobs = s.q(
        "SELECT j.id,j.title,j.raw,j.status FROM thread_items i JOIN jobs j ON j.id=i.ref WHERE i.thread=? AND i.kind='job'
           AND EXISTS (SELECT 1 FROM mine m WHERE m.job_id=j.id AND m.title=? AND m.status='open') ORDER BY j.finished, j.id",
        (thread, PICK_TITLE),
    );
    let open = |j: Row| Rec::of(s, j.i("id")).filter(|r| r.state == "open" && !busy(j.s("status"))).map(|r| (j, r));
    jobs.into_iter().filter_map(open).collect()
}

/// 대화 AI 가 읽은 뒤에 고르거나 넘어간 시안은 다시 맡기지 않는다.
pub fn of_thread(s: &Store, thread: i64, job: i64) -> Option<Row> {
    waiting(s, thread).iter().find(|(j, _)| j.i("id") == job)?;
    s.job(job)
}

/// 기다리는 시안을 바꾸거나 더 내 달라는 말인가.
fn speaks(text: &str, named: bool) -> bool {
    if ASIDE.is_match(text) {
        return INSTEAD.is_match(text);
    }
    named || !NEW.is_match(text) || AGAIN.is_match(text) || want::changes(text)
}

/// 이 글에 나오는 일 이름의 낱말 수.
fn hits(title: &str, text: &str) -> usize {
    let text = text.to_lowercase();
    let words = title.to_lowercase();
    let words = words.split(|c: char| !c.is_alphanumeric()).filter(|w| w.chars().count() > 1 && !["시안", "디자인"].contains(w));
    words.filter(|w| text.contains(*w)).count()
}

/// 이 말이 그 일의 시안을 가리키면 (가리킨 자리, (글자로 짚었나, 이름이 맞는 낱말 수)).
fn points(text: &str, j: &Row, rec: &Rec) -> Option<(usize, (bool, usize))> {
    let letter = pick::named(text, rec);
    let at = letter.into_iter().chain(DRAFT.find(text).map(|m| m.start())).min()?;
    let fits = OF.captures_iter(text).all(|c| j.s("title").contains(&c[1]) || j.s("raw").contains(&c[1]));
    fits.then(|| (at, (letter.is_some(), hits(j.s("title"), text))))
}

/// 이 말이 기다리는 시안을 두고 한 말이면 그 시안을 낸 일. last 는 아무것도 짚지 않은 말이 이어질 그 스레드의 마지막 일이다.
pub fn meant(s: &Store, thread: i64, text: &str, last: impl FnOnce() -> Option<Row>) -> Option<Row> {
    let text = text.split(ATT_MARK).next().unwrap_or("").trim();
    let jobs = waiting(s, thread);
    // 숫자만 가리킬 때는 고를 묶음이 하나이고 그 안에 있는 번호여야 한다.
    let number = NUMBER.captures(text).and_then(|c| c[1].parse::<usize>().ok()).filter(|_| jobs.len() == 1 && want::changes(text));
    let found = jobs.iter().filter_map(|(j, rec)| {
        let numbered = || number.filter(|&n| n <= rec.current().len()).map(|_| (0, (false, 0)));
        points(text, j, rec).or_else(numbered).map(|(at, rank)| (rank, at, j))
    });
    let (rank, at, j) = found.max_by_key(|x| x.0)?;
    // "A안 느낌으로 시안 두 개 만들어 줘"는 따로 '더'라고 하지 않아도 이어 하는 말이다.
    if !speaks(text, rank.0) {
        return None;
    }
    let other = last().filter(|l| l.i("id") != j.i("id"));
    let stays = other.is_some_and(|l| match Rec::of(s, l.i("id")) {
        // 고치고 있거나 고르고 난 시안도 그 일의 시안이다
        Some(rec) => rec.state != "open" && (number.is_some() || points(text, &l, &rec).is_some_and(|(_, own)| own >= rank)),
        // 마지막 일의 이름을 먼저 댔으면 그 일에 대한 말이다("안내문에 시안 그림도 넣어 줘")
        None => {
            let part = if ASIDE.is_match(text) || LIKE.is_match(text) { text } else { &text[..at] };
            hits(l.s("title"), part) > hits(j.s("title"), part)
        }
    });
    if stays {
        None
    } else {
        s.job(j.i("id"))
    }
}

/// 대화 AI 에게 보일 기다리는 시안과 짚는 법. 지금 놓고 이야기하는 결과(but)는 짚지 않아도 그 일로 가니 뺀다. 없으면 빈 글.
pub fn question(s: &Store, thread: i64, but: Option<i64>) -> String {
    let others = waiting(s, thread).into_iter().filter(|(j, _)| Some(j.i("id")) != but);
    let rows: Vec<String> = others
        .map(|(j, rec)| {
            let each: Vec<String> = rec.items.iter().map(|i| format!("{} {}", i.key, i.name)).collect();
            format!("- #{} {}: {}", j.i("id"), head(&one_line(j.s("title")), 80), head(&each.join(", "), 300))
        })
        .collect();
    if rows.is_empty() {
        return String::new();
    }
    format!(
        "\n\n[이 스레드에서 고르기를 기다리는 시안]\n{}\n사용자의 말이 이 시안을 고르거나 고치거나 더 내 달라는 말이면 \
         `[일로 넘김] [시안 #번호] 맡길 내용` 으로 넘긴다. 마지막 결과가 다른 일이어도 그렇게 하고, `[따로]` 는 쓰지 않는다. \
         그러면 그 시안을 낸 일이 이어서 한다.",
        rows.join("\n")
    )
}
