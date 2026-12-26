//! 읽은 블록 하나: 이름, 값, 적힌 글, 값의 이름.
use super::text::{brief, digits, own, write};
use super::value::{blank, mark, number, timely, when, CASH};
use super::{Form, ROWS};
use crate::util::{head, one_line};
use fancy_regex::Regex;
use std::collections::{BTreeSet, HashSet};
use std::sync::LazyLock;

/// 이름이 이것이면 기준선이다.
const LIMIT: [&str; 5] = ["기준선", "목표선", "기준", "limit", "threshold"];

rx! {
    ITEM = r"^\s*[-+•]\s+";
    // *이름 은 짚은 줄, *이름* 은 기운 글
    STAR = r"^\*(?!\*|[^*]+\*$)";
    MARKS = r"[*`]+|^\s*#+\s+|(?<!\S)_+(?=\S)|(?<=\S)_+(?!\S)";
    LOOSE = r",\s+|,(?!\d{3}(?!\d))|\s*[/;]\s*";
    BEFORE_UNIT = r"^\D*[\d,.\s]+";
    WORDY = r"^[A-Za-z가-힣]";
}

#[derive(Clone, Default)]
pub struct Data {
    pub want: Option<Form>,
    pub title: String,
    pub unit: String,
    /// 값의 이름. 늘 wide 개이고, 적지 않은 것은 빈 글
    pub names: Vec<String>,
    pub limit: Option<(String, f64)>,
    pub labels: Vec<String>,
    pub raw: Vec<Vec<String>>,
    pub cells: Vec<Vec<Option<f64>>>,
    pub hot: HashSet<usize>,
    /// 이름 자리에 값만 적은 것
    pub loose: Vec<f64>,
    pub flat: Vec<f64>,
    pub wide: usize,
    pub korean: bool,
    pub digits: usize,
}

fn is_value(c: &str) -> bool {
    let word = WORDY.is_match(c.trim_start_matches('약')).unwrap_or(false);
    number(c).is_some() && !word || when(c).is_some() || blank(c)
}

impl Data {
    pub fn read(body: &str, want: &str) -> Data {
        let mut d = Data { want: Form::of(want), ..Data::default() };
        let full = |x: &&str| !x.chars().all(|c| "|-: ".contains(c) || c.is_whitespace());
        let cells = |x: &str| ITEM.replace(x, "").trim().trim_matches('|').split('|').map(|c| c.trim().to_string()).collect::<Vec<_>>();
        let mut rows: Vec<Vec<String>> = body.split('\n').filter(full).take(ROWS + 1).map(cells).collect();
        d.wide = rows.iter().skip(1).map(|r| r.len() - 1).max().unwrap_or(0);
        // 머리 줄을 빠뜨리고 곧바로 값을 적기도 한다
        let bare = |r: &Vec<String>| r[1..].iter().all(|c| !c.is_empty() && is_value(c)) && (r.len() > 1 || number(&r[0]).is_some());
        if rows.first().is_some_and(|r| !bare(r)) {
            d.head(&rows.remove(0));
        }
        rows.iter().take(ROWS).for_each(|r| d.row(r));
        d.wide = d.raw.iter().map(Vec::len).max().unwrap_or(0);
        d.names.resize(d.wide, String::new());
        d.raw.iter_mut().for_each(|r| r.resize(d.wide, String::new()));
        d.cells = d.raw.iter().map(|r| r.iter().map(|c| number(c)).collect()).collect();
        let hangul = |s: &String| s.contains(|c| ('가'..='힣').contains(&c));
        d.korean = [&d.title, &d.unit].into_iter().chain(&d.names).chain(d.labels.iter().take(40)).any(hangul) || d.title.is_empty() && d.labels.is_empty();
        if d.unit.is_empty() {
            d.unit = d.same_unit();
        }
        d.flat = d.cells.iter().flatten().flatten().copied().collect();
        d.digits = digits(d.flat.iter().copied());
        d
    }

    fn head(&mut self, top: &[String]) {
        let mut top: Vec<String> = top.iter().map(|c| one_line(&c.replace(['*', '`', '#'], ""))).collect();
        let at = [2, 3, 1].into_iter().find(|i| top.get(*i).is_some_and(|c| Form::of(c).is_some()));
        if let Some(i) = at {
            self.want = Form::of(&top.remove(i));
        }
        let mut rest = top.split_off(1);
        self.title = head(&top[0], 80);
        // 종류 자리를 비워 두었거나 모르는 종류를 적었다
        if at.is_none() && self.wide > 0 && rest.len() == self.wide + 2 {
            rest.remove(1);
        }
        if at.is_none() && self.wide > 1 && rest.len() == self.wide {
            self.title.clear(); // 보통 표의 머리 줄처럼 적었다
        } else if at != Some(1) && !rest.is_empty() {
            self.unit = head(&rest.remove(0), 12);
        }
        self.names = rest.iter().map(|n| head(n, 40)).collect();
    }

    fn row(&mut self, r: &[String]) {
        let name = one_line(&MARKS.replace_all(&r[0], ""));
        let cells: Vec<String> = r[1..].iter().map(|c| head(&one_line(&c.replace(['*', '`'], "")), 40)).collect();
        if LIMIT.contains(&name.replace(' ', "").to_lowercase().as_str()) {
            if let Some(v) = cells.first().and_then(|c| number(c)) {
                self.limit = Some((name, v));
                return;
            }
        }
        if STAR.is_match(&r[0]).unwrap_or(false) {
            self.hot.insert(self.labels.len());
        }
        if cells.is_empty() {
            self.loose.extend(LOOSE.split(&name).flatten().filter_map(number));
        }
        self.labels.push(head(&name, 80));
        self.raw.push(cells);
    }

    /// 칸마다 똑같이 붙은 단위.
    fn same_unit(&self) -> String {
        let tails: BTreeSet<String> = self.raw.iter().flatten().filter(|c| number(c).is_some()).map(|c| BEFORE_UNIT.replace(c, "").into_owned()).collect();
        let odd = |t: &String| {
            t.chars().count() > 6 || ["시간", "분", "초"].iter().any(|w| t.starts_with(w)) || t.contains(|c: char| c.is_numeric() || mark(c).is_some())
        };
        tails.first().filter(|t| tails.len() == 1 && !odd(t)).cloned().unwrap_or_default()
    }

    pub fn say<'a>(&self, korean: &'a str, english: &'a str) -> &'a str {
        if self.korean {
            korean
        } else {
            english
        }
    }

    /// 단위까지 손수 적은 글.
    pub fn wrote(&self, i: usize, k: usize) -> Option<&str> {
        let raw = self.raw[i][k].as_str();
        let own = raw.contains(|c: char| !(c.is_numeric() || c.is_whitespace() || ",.+-−–".contains(c)));
        (own && raw.chars().count() <= 24).then_some(raw)
    }

    /// 줄 i 의 값 k 를 적는 글.
    pub fn text(&self, i: usize, k: usize) -> String {
        match self.cells[i][k] {
            None => self.say("값 없음", "No data").into(),
            Some(v) => self.wrote(i, k).map_or_else(|| self.show(v), str::to_string),
        }
    }

    /// 값 둘을 잇는 글. 단위가 같으면 한 번만 적는다.
    pub fn pair(&self, i: usize, sep: &str, j: usize, k: usize) -> String {
        let (a, b) = (self.text(i, j), self.text(i, k));
        let unit = if self.cash() { String::new() } else { write(0.0, &self.unit, 0).split_off(1) };
        format!("{}{sep}{b}", a.strip_suffix(&unit).filter(|_| b.ends_with(&unit)).unwrap_or(&a))
    }

    fn cash(&self) -> bool {
        self.unit.starts_with(CASH)
    }

    pub fn show(&self, v: f64) -> String {
        write(v, &self.unit, if self.digits > 0 && self.cash() { 2 } else { own(v, self.digits) })
    }

    /// 막대 위의 짧은 글: 단위 없이, 너무 길면 1.2조 처럼.
    pub fn bare(&self, v: f64) -> String {
        let s = write(v, "", own(v, self.digits));
        if s.chars().count() <= 8 {
            s
        } else {
            brief(v, &self.unit, self.korean, 0, v.abs())
        }
    }

    pub fn series(&self) -> Vec<String> {
        let name = |(i, n): (usize, &String)| if n.is_empty() { format!("{} {}", self.say("값", "Series"), i + 1) } else { n.clone() };
        self.names.iter().enumerate().map(name).collect()
    }

    /// 짚은 줄이 따로 있으면 나머지는 한 단계 연하게.
    pub fn dim(&self, i: usize) -> usize {
        usize::from(!self.hot.is_empty() && !self.hot.contains(&i))
    }

    /// 값 하나만 남긴 것. 기준선은 뗀다.
    pub fn column(&self, k: usize) -> Data {
        let (raw, cells) = (self.raw.iter().map(|r| vec![r[k].clone()]).collect(), self.cells.iter().map(|r| vec![r[k]]).collect::<Vec<_>>());
        let flat: Vec<f64> = cells.iter().flatten().flatten().copied().collect();
        let (title, unit, labels, hot) = (self.title.clone(), self.unit.clone(), self.labels.clone(), self.hot.clone());
        Data {
            title,
            unit,
            labels,
            hot,
            names: vec![self.names[k].clone()],
            raw,
            cells,
            digits: digits(flat.iter().copied()),
            flat,
            wide: 1,
            korean: self.korean,
            ..Data::default()
        }
    }

    /// 도표를 모르는 화면이 그리고, 베껴 쓸 수 있는 표.
    pub fn table(&self) -> Vec<Vec<String>> {
        if self.wide == 0 {
            return vec![];
        }
        let or = |s: &str, other: &str| if s.is_empty() { other.to_string() } else { s.to_string() };
        let mut top = vec![self.title.clone()];
        if self.wide > 1 {
            top.extend(self.names.iter().enumerate().map(|(i, n)| or(n, &(i + 1).to_string())));
        } else {
            top.push(or(&self.names[0], &or(&self.unit, self.say("값", "Value"))));
        }
        let cell = |i: usize, k: usize| if self.cells[i][k].is_some() { self.text(i, k) } else { self.raw[i][k].clone() };
        let row = |(i, l): (usize, &String)| std::iter::once(l.clone()).chain((0..self.wide).map(|k| cell(i, k).replace('−', "-"))).collect();
        let mut out: Vec<Vec<String>> = std::iter::once(top).chain(self.labels.iter().enumerate().map(row)).collect();
        if let Some((name, v)) = &self.limit {
            let mut last = vec![name.clone(), self.show(*v).replace('−', "-")];
            last.resize(self.wide + 1, String::new());
            out.push(last);
        }
        out
    }

    /// 분포에 쓸 값들.
    pub fn values(&self) -> &[f64] {
        if self.flat.is_empty() {
            &self.loose
        } else {
            &self.flat
        }
    }

    pub fn timely(&self) -> bool {
        timely(&self.labels)
    }
}
