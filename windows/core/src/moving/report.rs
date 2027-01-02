//! 무엇을 가져왔고 무엇을 두고 왔는지. 화면은 칸마다 읽고, 명령 창은 say() 를 그대로 찍는다.
use crate::i18n::{is_ko, t};
use crate::prelude::*;
use serde::Serialize;

/// 한 줄: 무엇이 몇 개, 이름들, 덧붙일 말.
#[derive(Clone, Debug, Default, Serialize)]
pub struct Line {
    pub what: String,
    pub n: usize,
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub names: Vec<String>,
    #[serde(skip_serializing_if = "String::is_empty")]
    pub say: String,
}

impl Line {
    pub fn new(what: &str, n: usize, say: impl Into<String>) -> Line {
        Line { what: what.into(), n, names: vec![], say: say.into() }
    }

    pub fn named(what: &str, names: Vec<String>, say: impl Into<String>) -> Line {
        Line { what: what.into(), n: names.len(), names, say: say.into() }
    }

    fn text(&self) -> String {
        const SHOWN: usize = 12;
        let mut out = format!("  {}", t(&self.what));
        if self.n > 0 {
            let n = commas(self.n);
            out += &if is_ko() { format!(" {n}개") } else { format!(" ({n})") };
        }
        if !self.names.is_empty() {
            out += &format!(": {}", self.names.iter().take(SHOWN).cloned().collect::<Vec<_>>().join(", "));
        }
        if self.names.len() > SHOWN {
            out += &format!(" {}", t(&format!("그리고 {}개 더", self.names.len() - SHOWN)));
        }
        if !self.say.is_empty() {
            out += &format!("\n    {}", t(&self.say));
        }
        out + "\n"
    }
}

fn commas(n: usize) -> String {
    let s = n.to_string();
    s.bytes().enumerate().fold(String::new(), |mut out, (i, b)| {
        if i > 0 && (s.len() - i).is_multiple_of(3) {
            out.push(',');
        }
        out.push(b as char);
        out
    })
}

#[derive(Clone, Debug, Default, Serialize)]
pub struct Report {
    pub ok: bool,
    /// 미리 보기만 했나
    pub dry: bool,
    pub from: String,
    /// 옛 기록에 마지막으로 적힌 때. 이 뒤에 옛 plop 에서 한 것은 들어 있지 않다
    pub until: f64,
    /// 옛 plop 이 아직 켜져 있나
    pub awake: bool,
    /// 원본이 깨져 백업에서 읽었으면 그 백업을 만든 때
    #[serde(skip_serializing_if = "Option::is_none")]
    pub backup: Option<f64>,
    pub brought: Vec<Line>,
    /// 두 번 하지 않게 꺼 둔 것
    pub off: Vec<Line>,
    pub left: Vec<Line>,
    /// 다시 넣어야 하는 것
    pub again: Vec<Line>,
    /// 깨져서 읽지 못한 것
    pub hurt: Vec<Line>,
    pub next: Vec<String>,
    /// 여기에 이미 기록이 있으면 그 까닭. 바꾸겠다고(over) 해야 가져온다
    #[serde(skip_serializing_if = "Option::is_none")]
    pub taken: Option<String>,
    /// 결과를 둔 작업 폴더를 찾지 못했나
    pub need_work: bool,
    /// 다시 켜야 하나
    pub restart: bool,
}

/// 가져온 것 하나를 적는다. 하나도 없으면 적지 않는다.
pub fn add(list: &mut Vec<Line>, line: Line) {
    if line.n > 0 {
        list.push(line);
    }
}

impl Report {
    /// 사람이 읽는 글.
    pub fn say(&self) -> String {
        let day = |at: f64| fmt("%Y-%m-%d %H:%M", at);
        let first = if self.dry {
            "가져올 것을 미리 봤어요. 아직 아무것도 적지 않았어요."
        } else {
            "가져왔어요. 이전 자료는 그대로 있어요."
        };
        let mut out = format!("{}\n{} {}\n", t(first), t("이전 자료:"), self.from);
        if self.until > 0.0 {
            out += &format!("{} {}\n", t("마지막 기록:"), day(self.until));
        }
        if let Some(at) = self.backup {
            out += &(t(&format!("이전 기록 파일이 손상되어 {} 백업에서 읽었어요.", day(at))) + "\n");
        }
        let parts = [
            ("가져온 것", &self.brought),
            ("꺼 둔 것", &self.off),
            ("두고 온 것", &self.left),
            ("다시 입력해야 하는 항목", &self.again),
            ("읽지 못한 것", &self.hurt),
        ];
        for (head, lines) in parts.iter().filter(|(_, l)| !l.is_empty()) {
            out += &format!("\n{}\n{}", t(head), lines.iter().map(Line::text).collect::<String>());
        }
        if !self.next.is_empty() {
            let steps = self.next.iter().enumerate().map(|(i, s)| format!("  {}. {}\n", i + 1, t(s))).collect::<String>();
            out += &format!("\n{}\n{steps}", t("이제 할 일"));
        }
        out
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_long_list_is_cut_but_counted() {
        let names: Vec<String> = (1..=1234).map(|n| format!("칸{n}")).collect();
        let text = Line::named("설정 칸", names, "그대로 있어요.").text();
        assert!(text.starts_with("  설정 칸 1,234개: 칸1, 칸2,") && text.ends_with("칸12 그리고 1222개 더\n    그대로 있어요.\n"), "{text}");
        assert_eq!(Line::new("그 밖", 0, "").text(), "  그 밖\n");
        assert_eq!(["7", "1,000", "12,345,678"], [7, 1000, 12_345_678].map(commas).each_ref().map(String::as_str));
    }
}
