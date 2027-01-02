//! 물음 한 문장을 다른 꼴로 바꾼다: 건너뛴 일의 이름, 단추에 적을 그 일의 이름.
use crate::i18n::shape::hangul;
use crate::threads::text::rx;

// '받아 오기', '켜지게 하기'처럼 앞말까지 있어야 알아듣는 것
rx!(ACT, r"(?:(?:켜지게|실행되게|만들어|바꿔|받아|읽어|써) )?\S+$");

/// 이어 주는 꼴 → 본디 말
const ENDS: [(&str, &str); 36] = [
    ("끝내", "끝내"),
    ("건너뛰어", "건너뛰"),
    ("비워", "비우"),
    ("달아", "달"),
    ("되돌려", "되돌리"),
    ("물어봐", "물어보"),
    ("건드려", "건드리"),
    ("다뤄", "다루"),
    ("올려", "올리"),
    ("보내", "보내"),
    ("만들어", "만들"),
    ("지워", "지우"),
    ("돌려", "돌리"),
    ("바꿔", "바꾸"),
    ("합쳐", "합치"),
    ("고쳐", "고치"),
    ("읽어", "읽"),
    ("열어", "열"),
    ("닫아", "닫"),
    ("풀어", "풀"),
    ("붙여", "붙이"),
    ("떼", "떼"),
    ("받아", "받"),
    ("넣어", "넣"),
    ("남겨", "남기"),
    ("옮겨", "옮기"),
    ("맡겨", "맡기"),
    ("적어", "적"),
    ("꺼내", "꺼내"),
    ("와", "오"),
    ("해", "하"),
    ("써", "쓰"),
    ("꺼", "끄"),
    ("켜", "켜"),
    ("봐", "보"),
    ("둬", "두"),
];

/// 물음의 끝을 뗀 말. 묻는 글이 아니면 그대로.
fn bare(question: &str) -> &str {
    let s = question.trim();
    s.trim_end_matches('?').strip_suffix("도 될까요").unwrap_or(s)
}

/// '파일을 지워도 될까요?' → '파일을 지우'. 모르는 말이면 None.
pub fn stem(question: &str) -> Option<String> {
    let s = bare(question);
    ENDS.iter().find_map(|(from, to)| Some(format!("{}{to}", s.strip_suffix(from)?)))
}

/// '파일을 지워도 될까요?' → '파일 지우기'
pub fn noun(question: &str) -> String {
    let Some(whole) = stem(question).map(|s| s + "기") else { return bare(question).into() };
    // 마지막 토씨(을/를)를 떼어 이름꼴로 만든다
    match whole.rsplit_once(' ') {
        Some((front, last)) => format!("{} {last}", front.strip_suffix(['을', '를']).filter(|f| !f.is_empty() && !f.ends_with(' ')).unwrap_or(front)),
        None => whole,
    }
}

/// '파일을 지우' → '파일을 지울까요?'
pub fn shall(stem: &str) -> String {
    const L: u32 = 8; // 받침 ㄹ 의 차례
    let Some(last) = stem.chars().next_back().filter(|c| hangul(*c)) else { return format!("{stem}까요?") };
    match (last as u32 - '가' as u32) % 28 {
        0 => format!("{}{}까요?", &stem[..stem.len() - last.len_utf8()], char::from_u32(last as u32 + L).unwrap_or(last)),
        L => format!("{stem}까요?"),
        _ => format!("{stem}을까요?"),
    }
}

/// '파일을 지워도 될까요?' → ('파일을 지울까요?', '지우기'). 한 가지 일이 아니거나 모르는 말이면 None.
pub fn will(question: &str) -> Option<(String, String)> {
    let base = stem(question).filter(|s| !s.contains("거나 "))?;
    if base == "댓글을 달" {
        return Some((shall(&base), "댓글 달기".into()));
    }
    let act = format!("{}기", ACT.find(&base)?.as_str());
    if act == "하기" {
        return None;
    }
    let short = act.strip_suffix("하기").filter(|s| s.chars().rev().take_while(|c| hangul(*c)).count() > 1).map(String::from);
    Some((shall(&base), short.unwrap_or(act)))
}
