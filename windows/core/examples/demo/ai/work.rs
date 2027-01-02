//! 맡은 일: 단계를 밟고, 도구를 쓰고, 파일을 만들고, 끝맺는 줄을 적는다. 글에 든 낱말에 따라 허용을 묻거나, 고르게 하거나, 한도에 걸린다.
use super::sort::any;
use super::Tool;
use crate::paint;
use plop_core::prelude::*;
use plop_core::util::sha256_hex;
use regex::Regex;
use std::path::PathBuf;

/// 맡은 일의 한 박자. 도구마다 제 꼴로 내보낸다.
pub enum Beat {
    Say(String),
    /// 도구(Claude 의 이름), 넣은 것, 나온 것
    Use(&'static str, Value, String),
    /// 파일을 정말 만든다
    Write(PathBuf, Vec<u8>),
    /// 이 명령을 해도 되는지 묻는다
    Permit(String),
    Choose(Value),
    Rest(f64),
    /// 사용 한도에 닿았다
    Limit,
    Fail(String),
}

pub struct Play {
    pub job: i64,
    pub beats: Vec<Beat>,
    pub end: String,
}

/// 일을 시키는 글에서 읽은 것.
struct Order {
    job: i64,
    title: String,
    text: String,
    steps: usize,
    /// 이어서 시킨 말
    again: bool,
    /// 이어 하기의 순서를 먼저 적어야 한다
    plan: bool,
}

fn grab(re: &str, text: &str) -> String {
    Regex::new(re).ok().and_then(|r| r.captures(text).map(|c| c[1].trim().to_string())).unwrap_or_default()
}

impl Order {
    fn read(prompt: &str) -> Order {
        let again = prompt.contains("[이어서 시키는 말]");
        let whole = grab(r"(?s)원문[^\]]*\]\n(.+?)(?:\n\n[\[(]|$)", prompt);
        let more = grab(r"(?s)\[이어서 시키는 말\]\n(.+?)(?:\n\n[\[(가-힣]|$)", prompt);
        let steps = Regex::new(r"(?m)^  \d+\. ").map(|r| r.find_iter(prompt).count()).unwrap_or(0);
        Order {
            job: grab(r"이 일의 번호는 (\d+)", prompt).parse().unwrap_or(0),
            title: grab(r"\[맡은 일\] (.+)", prompt),
            text: if again && !more.is_empty() { more } else { whole },
            steps: steps.max(1),
            again,
            plan: prompt.contains("[이어 계획]"),
        }
    }

    /// 결과 파일 이름. plop 은 "플롭-번호-이름" 으로 두기로 했다.
    fn file(&self, ext: &str) -> PathBuf {
        let named: String = if self.title.is_empty() { &self.text } else { &self.title }.chars().filter(|c| c.is_alphanumeric() || *c == ' ').collect();
        let name = named.split_whitespace().fold(String::new(), |n, w| if n.chars().count() + w.chars().count() < 20 { format!("{n}-{w}") } else { n });
        conf::drafts_dir().join(format!("플롭-{}{name}.{ext}", self.job))
    }

    fn shown(&self, ext: &str) -> String {
        self.file(ext).strip_prefix(conf::work_dir()).map(|p| p.to_string_lossy().replace('\\', "/")).unwrap_or_default()
    }
}

pub fn review(t: &Tool) -> Play {
    let end = t.t(
        "[단계 1]\n바뀐 곳을 하나씩 열어 봤어요.\n[검토]\n판정: 통과\n요약: 부탁한 것이 빠짐없이 들어갔고 틀린 곳이 없어요.\n파일: 없음",
        "[단계 1]\nI opened every change one by one.\n[검토]\n판정: 통과\n요약: Everything asked for is there, and nothing is wrong.\n파일: 없음",
    );
    Play { job: 0, beats: vec![Beat::Rest(3.0)], end }
}

pub fn play(t: &Tool, prompt: &str) -> Play {
    let o = Order::read(prompt);
    let mut p = Play { job: o.job, beats: vec![], end: String::new() };
    if o.plan {
        p.beats.push(Beat::Say(format!("[이어 계획] {}", t.t("바꿀 곳 찾기 | 고치기 | 다시 확인하기", "Find what to change | Change it | Check again"))));
    }
    if any(&o.text, &["실패", "멈춰", "fail"]) && t.first(o.job) {
        p.step(1, t.t("파일을 열어 보고 있어요.", "Opening the files."));
        p.beats
            .push(Beat::Fail(t.t("파일이 다른 프로그램에서 열려 있어 저장하지 못했어요.", "The file is open in another program, so it could not be saved.")));
        return p;
    }
    let writing = any(&o.text, &["초대장", "안내문", "invitation", "notice"]);
    p.step(
        1,
        if writing {
            t.t("처음 읽는 분도 바로 준비할 수 있게 꼭 필요한 내용을 추리고 있어요.", "I'm picking out what a first-time reader needs to prepare.")
        } else {
            t.t("필요한 것을 살펴보고 있어요.", "Looking at what is needed.")
        },
    );
    p.beats.push(Beat::Use("Glob", json!({"pattern": "**/*"}), t.t("파일 12개", "12 files")));
    if any(&o.text, &["한도", "limit"]) && !o.again {
        p.beats.push(Beat::Limit);
        return p;
    }
    if any(&o.text, &["허용", "설치", "권한", "install", "permission", "allow"]) {
        p.beats.push(Beat::Permit("npm install --save-dev prettier".into()));
    }
    let long = if any(&o.text, &["오래", "천천히", "long", "slow"]) { 12.0 } else { 1.0 };
    for n in 2..=o.steps {
        let line = match (writing, n) {
            (true, 2) => t.t(
                "언제 어디로 와야 하는지가 가장 중요해요. 날짜와 장소를 맨 앞에 두고 초안을 쓰고 있어요.",
                "Time and place come first. I'm drafting the opening around them.",
            ),
            (true, 3) => t.t("초안을 다 썼어요. 읽다가 막히는 곳이 없는지 한 문장씩 다듬고 있어요.", "The draft is ready. I'm smoothing out each sentence."),
            _ => {
                t.t("하나씩 만들고 있어요. 앞에서 정한 것과 어긋나지 않는지 보면서 가요.", "Building it piece by piece, checking it against what was decided.")
            }
        };
        p.step(n, line);
        p.beats.push(Beat::Rest(2.0 * long));
    }
    if any(&o.text, &["골라", "고르", "어느 쪽", "choose", "which"]) {
        p.beats.push(Beat::Choose(choice(t)));
    }
    p.make(t, &o);
    p
}

fn choice(t: &Tool) -> Value {
    json!({
        "q": t.t("어느 쪽으로 할까요?", "Which way should it go?"),
        "options": [
            {"label": t.t("짧고 간단하게", "Short and simple"), "does": t.t("꼭 필요한 것만 남겨요", "Keeps only what is needed")},
            {"label": t.t("자세하게", "Detailed"), "does": t.t("처음 보는 사람도 알 수 있게 풀어 써요", "Explains it for someone new")},
        ],
        "rec": 0, "why": t.t("한눈에 보여서 끝까지 읽게 돼요", "It can be read at a glance"), "hold": false,
    })
}

/// 폰에 부탁하고, 폰이 읽어 온 것이 오면 마저 끝낸다.
fn phone(t: &Tool, got: bool) -> String {
    if got {
        return t.t(
            "폰에서 읽은 일정과 하나씩 견줬어요.\n\n요약: 겹치는 약속이 없어요.\n바뀐 것: 모르던 것 → 폰의 일정까지 확인했어요\n파일: 없음",
            "Compared with what the phone sent.\n\n요약: Nothing clashes.\n바뀐 것: Not sure → Checked against the phone calendar\n파일: 없음",
        );
    }
    t.t(
        "폰의 일정을 봐야 알 수 있어요.\n\n요약: 폰의 일정을 읽으면 바로 견줄게요.\n파일: 없음\n아이폰: calendar.read | {\"from\": \"2026-10-15\", \"to\": \"2026-10-22\"} | 다음 한 주의 폰 일정을 볼게요",
        "I need the calendar on your phone.\n\n요약: I will compare as soon as I can read it.\n파일: 없음\n아이폰: calendar.read | {\"from\": \"2026-10-15\", \"to\": \"2026-10-22\"} | I will look at the phone calendar for the next week",
    )
}

impl Play {
    fn step(&mut self, n: usize, say: String) {
        self.beats.extend([Beat::Say(format!("[단계 {n}]\n{say}")), Beat::Rest(2.0)]);
    }

    /// 결과를 만들고 끝맺는 줄을 적는다. 무엇을 만들지는 부탁의 낱말이 정한다.
    fn make(&mut self, t: &Tool, o: &Order) {
        let here = std::env::current_dir().unwrap_or_default();
        let repo = here.join(".git").exists();
        self.beats.push(Beat::Say("[검토]".into()));
        if o.text.contains("[아이폰 결과") || any(&o.text, &["폰에서", "폰 일정", "phone"]) {
            self.end = phone(t, o.text.contains("[아이폰 결과"));
            return;
        }
        let lines = match () {
            _ if repo => self.code(t, o, here),
            _ if any(&o.text, &["시안", "draft"]) => self.drafts(t, o),
            _ if any(&o.text, &["그림", "사진", "포스터", "표지", "이미지", "picture", "photo", "poster", "cover"]) => self.picture(t, o),
            _ if any(&o.text, &["페이지", "화면", "웹", "page", "screen", "web"]) => self.page(t, o),
            _ => self.paper(t, o),
        };
        let more = if any(&o.text, &["확인", "check"]) {
            t.t(
                "확인할 것: 만든 것을 한 번 봐 주세요 | {file} | | 틀린 곳이 있으면 이어서 말해 주세요",
                "확인할 것: Please take a look at what I made. 봐 주세요 | {file} | | Tell me here if something is wrong",
            )
        } else {
            t.t("다음: 더 짧게 | 절반 길이로 줄여 줘", "다음: Make it shorter | Cut it to half the length")
        };
        self.end = format!("{lines}\n{more}").replace("{file}", &grab(r"(?m)^파일: (.+)$", &lines));
    }

    fn code(&mut self, t: &Tool, o: &Order, here: PathBuf) -> String {
        let name = ["style.css", "index.html", "README.md"].into_iter().find(|n| here.join(n).is_file()).unwrap_or("notes.md");
        let was = std::fs::read_to_string(here.join(name)).unwrap_or_default();
        let add = if name.ends_with(".css") {
            format!("\n/* {} */\n.notice {{\n  padding: 12px 16px;\n  border-radius: 12px;\n  background: #fff4e3;\n}}\n", o.title)
        } else {
            format!("\n<!-- {} -->\n", o.title)
        };
        self.beats.push(Beat::Write(here.join(name), format!("{was}{add}").into_bytes()));
        t.t(
            "안내 자리를 새로 만들고 다른 칸과 간격을 맞췄어요.\n\n요약: 부탁한 대로 화면을 고쳤어요.\n바뀐 것: 안내가 없었어요 → 화면 위에 안내가 보여요\n근거: 좁은 화면과 넓은 화면에서 눌러 봤어요\n파일: 없음",
            "I added a place for the notice and lined it up with the rest.\n\n요약: The screen now does what you asked.\n바뀐 것: No notice → The notice shows at the top\n근거: Clicked through it on a narrow and a wide screen\n파일: 없음",
        )
    }

    fn picture(&mut self, t: &Tool, o: &Order) -> String {
        let seed = u64::from_str_radix(&sha256_hex(format!("{}{}", o.job, o.text).as_bytes())[..8], 16).unwrap_or(1);
        self.beats.push(Beat::Write(o.file("png"), paint::poster(seed)));
        let ends = t.t(
            "요약: 그림을 한 장 그렸어요.\n바뀐 것: 없던 그림이 생겼어요\n파일: ",
            "요약: One picture is ready.\n바뀐 것: There was no picture → Now there is one\n파일: ",
        );
        format!("{}\n\n{ends}{}", t.t("밝은 색 셋만 써서 멀리서도 눈에 띄게 했어요.", "Only three bright colours, so it stands out from afar."), o.shown("png"))
    }

    /// 고를 시안 셋. 다시 시켜도 같은 이름에 새로 그려, 앞 시안이 덮이는 것까지 흉내 낸다.
    fn drafts(&mut self, t: &Tool, o: &Order) -> String {
        let seed = u64::from_str_radix(&sha256_hex(o.text.as_bytes())[..8], 16).unwrap_or(1);
        let names = [t.t("넓은 풍경", "Wide view"), t.t("가까운 모습", "Close up"), t.t("밤 분위기", "Night mood")];
        let mut lines = t.t(
            "세 가지로 그렸어요.\n\n요약: 시안 세 가지를 새로 그렸어요.\n바뀐 것: 없음\n파일: 없음",
            "I drew three.\n\n요약: Three new drafts are ready.\n바뀐 것: 없음\n파일: 없음",
        );
        for (i, (key, name)) in ["A", "B", "C"].into_iter().zip(names).enumerate() {
            let file = conf::drafts_dir().join(format!("플롭-{}-시안-{key}.png", o.job));
            let shown = file.strip_prefix(conf::work_dir()).map(|p| p.to_string_lossy().replace('\\', "/")).unwrap_or_default();
            self.beats.push(Beat::Write(file, paint::poster(seed + i as u64)));
            lines += &format!("\n시안: {key} | {name} | {} | {shown}", t.t("색과 자리를 다르게 잡았어요", "Different colours and layout"));
        }
        lines
    }

    fn page(&mut self, t: &Tool, o: &Order) -> String {
        let (title, body) = (
            if o.title.is_empty() { &o.text } else { &o.title },
            t.t(
                "눌러 볼 수 있는 작은 화면이에요. 폭을 줄여도 글이 넘치지 않아요.",
                "A small page you can click. The text never spills over, however narrow it gets.",
            ),
        );
        let button = t.t("눌러 보기", "Press me");
        let html = format!("<!doctype html><meta charset=utf-8><meta name=viewport content=\"width=device-width,initial-scale=1\"><title>{title}</title><style>body{{font:17px/1.6 system-ui;margin:0;padding:48px 24px;background:#fbf7f0;color:#2b2118}}main{{max-width:560px;margin:auto}}button{{font:inherit;padding:12px 20px;border:0;border-radius:12px;background:#c8643c;color:#fff}}</style><main><h1>{title}</h1><p>{body}</p><button onclick=\"this.textContent='✓'\">{button}</button></main>");
        self.beats.push(Beat::Write(o.file("html"), html.into_bytes()));
        let ends = t.t(
            "요약: 열어서 눌러 볼 수 있는 화면을 만들었어요.\n바뀐 것: 없던 화면이 생겼어요\n파일: ",
            "요약: There is now a page you can open and click.\n바뀐 것: No page → A page you can open\n파일: ",
        );
        format!("{}\n\n{ends}{}", t.t("좁은 화면부터 맞추고 넓은 화면을 봤어요.", "I fitted the narrow screen first, then the wide one."), o.shown("html"))
    }

    fn paper(&mut self, t: &Tool, o: &Order) -> String {
        let title = if o.title.is_empty() { cut(&o.text, 24) } else { o.title.clone() };
        let body = t.t(
            "## 한눈에\n\n부탁하신 것을 셋으로 나눠 봤어요. 먼저 할 것은 첫째예요.\n\n| 차례 | 할 것 | 걸리는 때 |\n|---|---|---|\n| 1 | 지금 있는 것 정리하기 | 오늘 |\n| 2 | 빠진 것 채우기 | 내일 |\n| 3 | 한 번 써 보고 고치기 | 이번 주 |\n\n## 이렇게 하면 돼요\n\n1. 있는 것을 한곳에 모아요.\n2. 같은 것끼리 묶고 하나만 남겨요.\n3. 빠진 것을 적고 하나씩 채워요.\n\n> 셋째는 써 보면서 바뀔 수 있어요.\n",
            "## At a glance\n\nI split it into three parts. Start with the first.\n\n| Order | What | When |\n|---|---|---|\n| 1 | Tidy what is there | Today |\n| 2 | Fill in what is missing | Tomorrow |\n| 3 | Use it once and adjust | This week |\n\n## How\n\n1. Bring everything into one place.\n2. Group what repeats and keep one of each.\n3. Write down what is missing and fill it in.\n\n> The third may change once you use it.\n",
        );
        self.beats.push(Beat::Write(o.file("md"), format!("# {title}\n\n{body}").into_bytes()));
        let ends = t.t(
            "요약: 셋으로 나눠 한 장에 정리했어요.\n바뀐 것: 흩어져 있던 것 → 차례가 있는 한 장\n파일: ",
            "요약: It is now one page in three parts.\n바뀐 것: Scattered notes → One page with an order\n파일: ",
        );
        format!("{}\n\n{ends}{}", t.t("먼저 할 것이 보이게 차례를 앞에 두었어요.", "The order comes first, so you can see where to start."), o.shown("md"))
    }
}
