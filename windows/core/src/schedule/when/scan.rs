//! 글의 한 자리에서 때 조각("다음 주", "월요일", "아침", "8시 반", "에")을 차례로 읽는다. 뜻은 ko.rs 가 정한다.
use fancy_regex::Regex;
use std::sync::LazyLock;

type Captures<'t> = fancy_regex::Captures<'t, str>;

pub const DAYS: &str = "월화수목금토일";
pub const NUMBERS: &str = "열한|열두|한|두|세|네|다섯|여섯|일곱|여덟|아홉|열";
const NUMS: [(&str, i64); 12] =
    [("한", 1), ("두", 2), ("세", 3), ("네", 4), ("다섯", 5), ("여섯", 6), ("일곱", 7), ("여덟", 8), ("아홉", 9), ("열", 10), ("열한", 11), ("열두", 12)];

/// 늘어놓은 요일: "월요일이랑 목요일", "월·수요일", "월, 수, 금요일"
pub const DAY_ROW: &str = r"(?:[월화수목금토일]\s*[,·ㆍ/]\s*)*[월화수목금토일]요일(?:\s*(?:[,·ㆍ/]|이랑|랑|하고|와|과|및)?\s*(?:[월화수목금토일]\s*[,·ㆍ/]\s*)*[월화수목금토일]요일)*";

/// 한 자리에서 맞춰 보는 조각들. 모두 그 자리에서 시작해야 한다.
macro_rules! pieces {
    ($($name:ident = $pat:expr;)*) => {
        $(static $name: LazyLock<Regex> = LazyLock::new(|| Regex::new(&format!("^(?:{})", $pat.replace("{N}", NUMBERS).replace("{DAYS}", DAY_ROW))).unwrap());)*
    };
}

pieces! {
    EVERY = r"(\d{1,3})\s*(분|시간)\s*마다|({N})\s*시간\s*마다|매\s*시간(?:마다)?";
    DAILY = r"매일매일|매일|날마다";
    WORKDAYS = r"(평일|주중|주말)(마다)?";
    WEEKLY = r"(?:매주|주마다)(?:\s*([월화수목금토일](?:(?:\s*[,·ㆍ/]\s*|\s*)[월화수목금토일]){1,6})(?:요일)?(?=\s|마다|에|$))?";
    MONTHLY = r"(?:매달|매월|달마다)(?:\s*(?:(\d{1,2})\s*일|(말일|마지막\s*날)))?";
    WEEKDAYS = "{DAYS}";
    LATER = r"(?:(\d{1,3})\s*시간\s*(\d{1,2})\s*분|(\d{1,3}|{N})\s*(분|시간|일|주))\s*(뒤|후|있다가|이따가|있다)";
    DAY_WORD = r"(오늘|내일모레|내일|모레|글피)";
    WEEK_DAY = r"(이번\s*주|다음\s*주|담주)\s*([월화수목금토일])요일";
    // "5일치·5일간"은 기간, "5일 치과·5일 간담회"는 날짜
    DATE = r"(?:(20\d\d)\s*년\s*)?(?:(\d{1,2})\s*월\s*|(다음\s*달)\s*)(\d{1,2})\s*일(?!\s*(?:뒤|후|동안|째|(?:간|치)(?=\s|$|[을를의은는이가도만에,.])))";
    DAY_NUM = r"(\d{1,2})\s*일(?!\s*(?:뒤|후|동안|째|(?:간|치)(?=\s|$|[을를의은는이가도만에,.])|마다|에\s*한))(?=\s|에|$|,|[(（][월화수목금토일])";
    YMD = r"(20\d\d)\s?([-./])\s?(\d{1,2})\s?\2\s?(\d{1,2})\.?(?!\d)";
    // 날짜 뒤에 덧붙인 요일: "12월 26일(토) 오후 3시"
    DAY_MARK = r"\s*[(（]\s*[월화수목금토일](?:요일)?\s*[)）]|\s*[월화수목금토일]요일(?!\s*마다)|\s+[월화수목금토일](?=\s+(?:오전|오후|아침|점심|낮|저녁|밤|새벽|\d{1,2}\s*(?:시|:)))";
    PART = r"(오전|오후|아침|점심|낮|저녁|밤|새벽)";
    NOON = r"(정오|자정)";
    CLOCK = r"(\d{1,2}):(\d{2})(?!\d)";
    HOUR = r"(?:(\d{1,2})|({N}))\s*시(?!간)(?:\s*(?:(\d{1,2})\s*분(?!\s*(?:뒤|후|마다|동안|간|짜리|안))|(반)))?";
    BETWEEN = r"(?:에는|엔|에|은|는)\s+";
    CLOSE = r"\s*(쯤)?\s*(에는|에|엔|마다|부터|까지)?";
    MADA = r"마다";
}

/// 때 표현이 시작할 수 있는 말.
pub static START: LazyLock<regex::Regex> = LazyLock::new(|| {
    let words = r"매일|매주|매달|매월|매\s*시간|날마다|달마다|주마다|평일|주중|주말|오늘|내일|모레|글피|이번\s*주|다음\s*주|담주|다음\s*달|오전|오후|아침|점심|낮|저녁|밤|새벽|정오|자정|\d";
    regex::Regex::new(&format!(r"{words}|(?:{NUMBERS})\s*시|(?:[월화수목금토일]\s*[·ㆍ/]\s*)*[월화수목금토일]요일")).unwrap()
});

/// 되풀이. 시각은 뒤에 붙는다.
#[derive(Clone, Debug, PartialEq)]
pub enum Repeat {
    /// 몇 분마다
    Every(i64),
    Daily,
    /// 요일을 아직 말하지 않았으면 None
    Weekly(Option<Vec<u32>>),
    /// 날. -1 은 말일
    Monthly(Option<i64>),
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Day {
    /// 오늘부터 며칠
    Ahead(i64),
    /// 요일과, 이번 주(0)·다음 주(1)
    Week(u32, Option<i64>),
    Date {
        year: Option<i32>,
        month: Option<u32>,
        day: u32,
    },
    /// 다음 달의 며칠
    NextMonth(u32),
    /// 달 없이 며칠
    Num(u32),
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Close {
    /// 에
    At,
    /// 마다
    Each,
    /// 부터
    From,
    /// 까지
    Until,
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Said {
    pub hour: u32,
    pub min: u32,
    /// 24시로 적었나("15:00", "정오")
    pub exact: bool,
}

/// 때 표현 한 덩어리에서 읽은 것.
#[derive(Clone, Debug, Default)]
pub struct Slots {
    pub rep: Option<Repeat>,
    /// 지금부터 몇 분 뒤
    pub rel: Option<i64>,
    /// "30분 뒤"처럼 조사 없이는 내용일 수도 있는 말("30분 뒤 회의")
    pub soft: bool,
    pub day: Option<Day>,
    pub part: Option<String>,
    pub hm: Option<Said>,
    pub close: Option<Close>,
}

fn at<'t>(re: &Regex, t: &'t str) -> Option<Captures<'t>> {
    re.captures(t).ok().flatten()
}

fn end(re: &Regex, t: &str) -> usize {
    at(re, t).map_or(0, |c| c[0].len())
}

/// 숫자나 "세", "열두"를 수로.
pub fn count(s: &str) -> Option<i64> {
    NUMS.iter().find(|(k, _)| *k == s).map(|(_, n)| *n).or_else(|| s.parse().ok())
}

fn day_index(c: char) -> Option<u32> {
    DAYS.chars().position(|d| d == c).map(|i| i as u32)
}

/// 글 속의 요일 글자들(차례대로, 겹치지 않게). "요일"의 '일'은 날이 아니다.
pub fn day_list(s: &str) -> Vec<u32> {
    let mut out: Vec<u32> = s.replace("요일", "").chars().filter_map(day_index).collect();
    out.sort_unstable();
    out.dedup();
    out
}

fn num(c: &Captures, i: usize) -> Option<i64> {
    c.get(i).and_then(|m| count(m.as_str()))
}

impl Slots {
    pub fn any(&self) -> bool {
        self.rep.is_some() || self.rel.is_some() || self.day.is_some() || self.part.is_some() || self.hm.is_some()
    }

    fn free(&self) -> bool {
        self.day.is_none() && self.rep.is_none()
    }

    /// 되풀이와 "30분 뒤". 읽었으면 그 길이.
    fn repeat(&mut self, t: &str) -> Option<usize> {
        if self.rep.is_none() {
            if let Some(c) = at(&EVERY, t) {
                let n = num(&c, 1).map(|n| if &c[2] == "시간" { n * 60 } else { n });
                self.rep = Some(Repeat::Every(n.or_else(|| num(&c, 3).map(|n| n * 60)).unwrap_or(60)));
                self.close = Some(Close::Each);
                return Some(c[0].len());
            }
            if let Some(c) = at(&LATER, t).filter(|_| self.rel.is_none()) {
                let one = |unit: &str| match unit {
                    "분" => 1,
                    "시간" => 60,
                    "일" => 1440,
                    _ => 10080,
                };
                self.rel = match num(&c, 1) {
                    Some(h) => Some(h * 60 + num(&c, 2).unwrap_or(0)),
                    None => num(&c, 3).map(|n| n * one(&c[4])),
                };
                self.soft = matches!(&c[5], "뒤" | "후");
                return Some(c[0].len());
            }
            if let Some(c) = at(&DAILY, t) {
                self.rep = Some(Repeat::Daily);
                return Some(c[0].len());
            }
            if let Some(c) = at(&WORKDAYS, t).filter(|_| self.day.is_none()) {
                self.rep = Some(Repeat::Weekly(Some(if &c[1] == "주말" { vec![5, 6] } else { vec![0, 1, 2, 3, 4] })));
                if c.get(2).is_some() {
                    self.close = Some(Close::Each);
                }
                return Some(c[0].len());
            }
            if let Some(c) = at(&WEEKLY, t) {
                self.rep = Some(Repeat::Weekly(c.get(1).map(|m| day_list(m.as_str()))));
                return Some(c[0].len());
            }
            if let Some(c) = at(&MONTHLY, t) {
                self.rep = Some(Repeat::Monthly(if c.get(2).is_some() { Some(-1) } else { num(&c, 1) }));
                return Some(c[0].len());
            }
        }
        None
    }

    /// 요일과 날짜.
    fn date(&mut self, t: &str) -> Option<usize> {
        if let Some(c) = at(&WEEK_DAY, t).filter(|_| self.free()) {
            self.day = Some(Day::Week(day_list(&c[2]).first().copied()?, Some(i64::from(!c[1].starts_with("이번")))));
            return Some(c[0].len());
        }
        if let Some(n) = at(&WEEKDAYS, t).filter(|_| self.day.is_none()).and_then(|c| self.weekdays(t, c[0].len(), &c[0])) {
            return Some(n);
        }
        if let Some(c) = at(&DAY_WORD, t).filter(|_| self.free()) {
            self.day = Some(Day::Ahead(match &c[1] {
                "오늘" => 0,
                "내일" => 1,
                "글피" => 3,
                _ => 2,
            }));
            return Some(c[0].len());
        }
        let whole = |c: &Captures| c[0].len() + end(&DAY_MARK, &t[c[0].len()..]);
        if let Some(c) = at(&DATE, t).filter(|_| self.free()) {
            let day = num(&c, 4)? as u32;
            self.day = Some(match num(&c, 2) {
                Some(m) => Day::Date { year: num(&c, 1).map(|y| y as i32), month: Some(m as u32), day },
                None => Day::NextMonth(day),
            });
            return Some(whole(&c));
        }
        if let Some(c) = at(&YMD, t).filter(|_| self.free()) {
            self.day = Some(Day::Date { year: num(&c, 1).map(|y| y as i32), month: num(&c, 3).map(|m| m as u32), day: num(&c, 4)? as u32 });
            return Some(whole(&c));
        }
        let c = at(&DAY_NUM, t).filter(|_| self.day.is_none() && self.hm.is_none())?;
        match &mut self.rep {
            Some(Repeat::Monthly(day @ None)) => {
                *day = num(&c, 1);
                Some(c[0].len())
            }
            None => {
                self.day = Some(Day::Num(num(&c, 1)? as u32));
                Some(whole(&c))
            }
            _ => None,
        }
    }

    /// "월요일마다", "화요일이랑 목요일마다", "매주 월요일", "월요일". 못 쓰는 말이면 None.
    fn weekdays(&mut self, t: &str, n: usize, said: &str) -> Option<usize> {
        let days = day_list(said);
        if let Some(Repeat::Weekly(slot @ None)) = &mut self.rep {
            *slot = Some(days);
            return Some(n);
        }
        if self.rep.is_some() {
            return None;
        }
        if at(&MADA, &t[n..]).is_some() {
            self.rep = Some(Repeat::Weekly(Some(days)));
            self.close = Some(Close::Each);
            return Some(n + "마다".len());
        }
        if days.len() == 1 {
            self.day = Some(Day::Week(days[0], None));
            return Some(n);
        }
        None
    }

    /// 오전·오후와 시각.
    fn time(&mut self, t: &str) -> Option<usize> {
        if self.hm.is_some() {
            return None;
        }
        if let Some(c) = at(&NOON, t) {
            self.hm = Some(Said { hour: if &c[1] == "정오" { 12 } else { 0 }, min: 0, exact: true });
            return Some(c[0].len());
        }
        if let Some(c) = at(&PART, t).filter(|_| self.part.is_none()) {
            self.part = Some(c[1].to_string());
            return Some(c[0].len());
        }
        if let Some(c) = at(&CLOCK, t) {
            self.hm = Some(Said { hour: num(&c, 1)? as u32, min: num(&c, 2)? as u32, exact: true });
            return Some(c[0].len());
        }
        let c = at(&HOUR, t)?;
        let min = num(&c, 3).unwrap_or(if c.get(4).is_some() { 30 } else { 0 });
        self.hm = Some(Said { hour: num(&c, 1).or_else(|| num(&c, 2))? as u32, min: min as u32, exact: false });
        Some(c[0].len())
    }

    /// 뒤에 붙은 조사. 붙은 길이.
    fn close(&mut self, t: &str) -> usize {
        let Some(c) = at(&CLOSE, t).filter(|c| c.get(1).is_some() || c.get(2).is_some()) else { return 0 };
        let got = match c.get(2).map(|m| m.as_str()) {
            Some("에" | "에는" | "엔") => Some(Close::At),
            Some("마다") => Some(Close::Each),
            Some("부터") => Some(Close::From),
            Some("까지") => Some(Close::Until),
            _ => None,
        };
        if self.close == Some(Close::Each) {
            // "월요일마다 8시에"의 '에'까지 읽는다. "월요일마다 8시까지"는 마감이라 그대로 남긴다
            return if matches!(got, Some(Close::From | Close::Until)) { 0 } else { c[0].len() };
        }
        self.close = got;
        c[0].len()
    }
}

/// pos 에서 때 조각을 차례로 읽는다 → (읽은 것, 끝난 자리). 아무것도 못 읽으면 None.
pub fn scan(text: &str, pos: usize) -> Option<(Slots, usize)> {
    let mut s = Slots::default();
    let mut i = pos;
    loop {
        let j = i + text[i..].len() - text[i..].trim_start_matches([' ', '\t', ',']).len();
        let t = &text[j..];
        if let Some(n) = s.repeat(t).or_else(|| s.date(t)).or_else(|| s.time(t)) {
            i = j + n;
            continue;
        }
        // "내일은 아침에 8시에": 조각 사이의 조사는 건너뛴다
        let gap = if s.any() { end(&BETWEEN, &text[i..]) } else { 0 };
        if gap > 0 && START.find(&text[i + gap..]).is_some_and(|m| m.start() == 0) {
            i += gap;
            continue;
        }
        break;
    }
    if !s.any() {
        return None;
    }
    i += s.close(&text[i..]);
    Some((s, i))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn pieces_are_read_in_order() {
        let (s, end) = scan("매주 화요일이랑 목요일 오후 3시 반에 보고서 써 줘", 0).unwrap();
        assert_eq!(s.rep, Some(Repeat::Weekly(Some(vec![1, 3]))));
        assert_eq!((s.part.as_deref(), s.hm, s.close), (Some("오후"), Some(Said { hour: 3, min: 30, exact: false }), Some(Close::At)));
        assert_eq!(&"매주 화요일이랑 목요일 오후 3시 반에 보고서 써 줘"[end..], " 보고서 써 줘");
    }

    #[test]
    fn a_span_of_days_is_not_a_date() {
        assert!(scan("5일치 자료", 0).is_none());
        assert_eq!(scan("5일 치과", 0).unwrap().0.day, Some(Day::Num(5)));
    }
}
