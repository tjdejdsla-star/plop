//! 앱이나 단축어를 시켜 남에게 보내는 명령인가. 명령이 돌리는 스크립트 속까지 본다.
//! 메일과 메신저는 되돌릴 수 없어서 어느 단계에서든 받는 사람을 카드로 보인다. 글자를 쪼개 숨긴 것과 묶은 프로그램 속은 못 본다.
use super::place::{Ground, Spot};
use super::runs;
use super::shell::progs::{self, has, plain};
use super::shell::{scan_with, Prog, Scan, Shell};
use super::words::MAIL_CODE;
use parking_lot::Mutex;
use regex::Regex;
use std::collections::HashSet;
use std::sync::LazyLock;

/// 메일이나 메신저 앱을 만진 일들. 다른 앱을 보기 전까지는 앱 이름 없는 누르기도 거기에 하는 것으로 본다.
#[derive(Default)]
pub struct Touched(Mutex<HashSet<i64>>);

pub struct Look<'a> {
    pub g: &'a Ground,
    pub cwd: &'a Spot,
    pub job: Option<i64>,
    pub touched: &'a Touched,
    /// 맨 앞에 있는 앱의 이름표("?" 는 읽지 못함, 빈 글은 그런 것이 없는 컴퓨터)
    pub front: &'a dyn Fn() -> String,
}

/// 명령이 돌리는 글을 한데 모은 것.
#[derive(Default)]
struct Told {
    text: String,
    /// 다른 앱을 부리는가
    drives: bool,
    /// 더 볼 것 없이 보내는 것이다
    sends: bool,
    /// 무엇을 시키는지 속을 볼 수 없다
    dark: bool,
}

/// 명령을 다 읽고 난 답.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Seen {
    Nothing,
    /// 보내는 것은 안 보이지만 속을 다 못 봤다
    Dark,
    Sends,
}

const WHO: &str = "(?:Mail|Messages|Microsoft Outlook|Outlook|Spark|KakaoTalk|Telegram|Slack|Discord|WhatsApp|LINE|Signal|메일|메시지|카카오톡|텔레그램)";

fn re(s: &str) -> Regex {
    Regex::new(&s.replace("WHO", WHO)).unwrap()
}

/// 앱을 가리키는 꼴: app "Mail" · Application('Mail') · --app Mail · open -a Mail · set n to "Mail" · processes["Mail"] · 이름표
static APP: LazyLock<Regex> = LazyLock::new(|| {
    re(concat!(
        r#"(?i:(?:\bapp(?:lication)?s?\b|\bprocess\b|\bopen\b[\s\\"',]+-\w*a|\bactivate\b)[\s\\"'(=:,]{1,12}(?:/System)?(?:/Applications/)?WHO(?:\.app)?(?:[^A-Za-z가-힣]|$))"#,
        r#"|["']WHO\.app\\?["']|(?:\bset\s+\w+\s+to\s+|\bcopy\s+|(?:^|[^=!<>])=\s*)\\?["']WHO(?:\.app)?\\?["']"#,
        r#"|(?i:(?:process(?:es)?\s*(?:\[|\.\s*byName\s*\(|\.\s*whose\s*\(\s*\{\s*name\s*:(?:\s*\{\s*\w+\s*:)?)|\.name\(\)\s*={2,3})\s*\\*["'`]WHO\\*["'`])"#,
        r"|com\.apple\.(?:mail|MobileSMS|iChat)\b|com\.kakao",
    ))
});
/// 앱 자리에 변수가 온 꼴. 이때는 어디든 따옴표로 싸인 이름이 그 값일 수 있다
static SOME_APP: LazyLock<Regex> = LazyLock::new(|| {
    re(concat!(
        r#"(?i)--app(?:[\\"']*\s*[=,]\s*|\s+)(?:[\\"']*[$%{]|[A-Za-z_]\w*\s*[\[\]).+])|\b(?:application|process)\b(?:\s*\(\s*|\s+)(?:id\s+)?(?:[\\"']+[$%{]|[A-Za-z_(]\w*)"#,
        r#"|\bopen\b[\s\\"',]+-\w*a[\s\\"',]+[$%{]|process(?:es)?\s*(?:\[|\.\s*byName\s*\(|\.\s*whose\s*\(\s*\{\s*name\s*:)\s*[A-Za-z_]\w*\s*[\]).}\[]"#,
    ))
});
static QUOTED: LazyLock<Regex> = LazyLock::new(|| re(r#"(?i)["']WHO(?:\.app)?\\?["']"#));
static BARE: LazyLock<Regex> = LazyLock::new(|| re(r"(?:^|\s)WHO(?:\s|$)"));
static BUNDLE: LazyLock<Regex> =
    LazyLock::new(|| re(r"(?i)com\.apple\.(?:mail|MobileSMS)|outlook|readdle\.smartemail|kakao|telegram|slack|discord|whatsapp|line\b|signal"));
/// 코드가 앱을 부리는 길
static DRIVE: LazyLock<Regex> = LazyLock::new(|| {
    re(
        r"(?i)\bosascript\b|\bosacompile\b|\bagent-desktop\b|\bcliclick\b|NSAppleScript|NSUserAppleScriptTask|ScriptingBridge|SBApplication|OSAScript|\bappscript\b|AXUIElement|CGEvent|pyautogui",
    )
});
/// 코드가 메일을 보내거나 단축어를 돌리는 길
static POST: LazyLock<Regex> = LazyLock::new(|| {
    re(
        r#"(?i)\bshortcuts\b["',\s]+run\b|shortcuts://|\bsendmail\b|\bmsmtp\b|\bsmtplib\b|\bnodemailer\b|smtps?://|Outlook\.Application|\bSmtpClient\b|MAPI\.Session|CDO\.Message|Send-MailMessage"#,
    )
});
static ACT: LazyLock<Regex> = LazyLock::new(|| {
    re(
        r"(?i)\bsend|\breply|\bforward|\bredirect|outgoing|\bclick|keystroke|key\s*code|key-down|\bpress|AXPress|perform|\btype\b|set-value|\bselect\b|toggle|mouse-|\bdrag\b|(?:run|load) script|do shell|\beval\b|character id|CGEvent|\bservice\b|\bcliclick\b",
    )
});
static PRESS: LazyLock<Regex> = LazyLock::new(|| re(r"(?i)keystroke|key\s*code|key-down|\bclick\b|\bpress\b|AXPress|mouse-click|\bcliclick\b|CGEvent"));
/// 화면 전체에 하는 누르기: 앞에 있는 앱으로 간다
static AT_FRONT: LazyLock<Regex> = LazyLock::new(|| re(r"(?i)System Events|\bcliclick\b|CGEvent|\bpyautogui\b|keystroke|key\s*code|key-down"));
static ONE_APP: LazyLock<Regex> =
    LazyLock::new(|| re(r#"(?i)(?:--app[\s=]+|(?:\btell\s+app(?:lication)?s?\b|\bApplication)\s*[("']\s*)["']?[A-Za-z가-힣0-9._ -]{2,40}"#));

fn one_app(text: &str) -> bool {
    ONE_APP.is_match(text) && !AT_FRONT.is_match(text)
}

/// 어느 앱인지 적지 않은 누르기가 있는가. 옆 명령에 적힌 다른 앱은 이 누르기의 것이 아니라 토막마다 본다.
fn loose(text: &str) -> bool {
    text.split([';', '&', '|', '\n']).map(|p| p.split(" #").next().unwrap_or("")).any(|p| PRESS.is_match(p) && !one_app(p))
}

impl Look<'_> {
    pub fn read(&self, sh: Shell, cmd: &str) -> Seen {
        let mut told = Told::default();
        self.gather(sh, cmd, self.cwd, &[], 0, &mut told);
        match told {
            // 못 읽은 것이 메일이나 메신저 앞에 있으면 보내는 것으로 본다
            _ if told.sends || told.drives && self.drives(&told.text, cmd) || told.dark && APP.is_match(cmd) => Seen::Sends,
            _ if told.dark => Seen::Dark,
            _ => Seen::Nothing,
        }
    }

    /// 메일이나 메신저 앱을 부려 보내는가.
    fn drives(&self, t: &str, cmd: &str) -> bool {
        let named = APP.is_match(t) || SOME_APP.is_match(t) && (QUOTED.is_match(t) || t.contains("argv") && BARE.is_match(cmd));
        let mut touched = self.touched.0.lock();
        if named {
            touched.extend(self.job);
            return ACT.is_match(t);
        }
        let mine = self.job.is_some_and(|j| touched.contains(&j));
        if loose(t) {
            drop(touched);
            let front = if mine { String::new() } else { (self.front)() };
            return mine || front == "?" || BUNDLE.is_match(&front);
        }
        if let Some(j) = self.job.filter(|_| one_app(t) && cmd.contains("agent-desktop snapshot")) {
            touched.remove(&j); // 이제 다른 앱을 본다
        }
        false
    }

    fn gather(&self, sh: Shell, text: &str, cwd: &Spot, args: &[String], deep: u8, out: &mut Told) {
        if sh == Shell::Bash && super::flow::note_target(text).is_some_and(super::flow::document) {
            return; // 안내문에 적은 메일 예시는 실제 발송이 아니다
        }
        let Some(res) = scan_with(sh, text, args) else {
            out.sends |= POST.is_match(text) || MAIL_CODE.is_match(text);
            return out.add(text, DRIVE.is_match(text));
        };
        if !res.fed && res.progs.iter().all(|p| progs::reads(p) && !drives(p)) {
            return; // 찾아보고 읽기만 하는 글은 돌지 않는다
        }
        let coded = has_coder(&res) && (res.fed || !res.code.is_empty());
        let said = |p: &Prog| !progs::reads(p) && p.name != "git" && p.args.iter().any(|a| MAIL_CODE.is_match(a));
        out.sends |= res.progs.iter().any(|p| posts(p) || said(p)) || (coded || !matches!(sh, Shell::Bash)) && MAIL_CODE.is_match(text);
        out.add(text, res.progs.iter().any(drives) || coded && DRIVE.is_match(text));
        out.dark |= runs::hidden(self.g, &res, cwd);
        for s in runs::opened(self.g, &res, cwd, text) {
            if super::script::note_target(&s).is_some_and(super::flow::document) {
                continue;
            }
            match runs::shell_of(&s.path, &s.body).filter(|_| deep < 2) {
                Some(sh) => self.gather(sh, &s.body, s.here.as_ref().unwrap_or(cwd), &s.args, deep + 1, out),
                None => {
                    out.sends |= POST.is_match(&s.body);
                    out.add(&s.body, DRIVE.is_match(&s.body));
                }
            }
        }
    }
}

impl Told {
    fn add(&mut self, text: &str, drives: bool) {
        self.text += text;
        self.text.push('\n');
        self.drives |= drives;
    }
}

fn has_coder(res: &Scan) -> bool {
    res.progs.iter().any(|p| has(progs::CODERS, &p.name))
}

fn drives(p: &Prog) -> bool {
    matches!(p.name.as_str(), "osascript" | "osacompile" | "agent-desktop" | "cliclick")
}

/// 무엇을 하는지 볼 수 없는 단축어와, 메일을 부치는 프로그램(sendmail 과 mail 은 다른 보내기와 함께 본다).
fn posts(p: &Prog) -> bool {
    match p.name.as_str() {
        "shortcuts" => p.args.first().is_some_and(|a| a == "run"),
        "automator" => !plain(&p.args).is_empty(),
        "msmtp" | "swaks" => true,
        "open" => p.args.iter().any(|a| a.starts_with("shortcuts://")),
        "curl" => p.args.iter().any(|a| a.starts_with("smtp://") || a.starts_with("smtps://")),
        _ => false,
    }
}
