//! 지금 plop(파이썬)과 한 벌인 화면에서, 담을 컴퓨터나 본체에 없는 것을 뺀다. 바꿀 자리가 사라지면 짓기를 멈춰 알린다.

fn swap(s: String, from: &str, to: &str) -> String {
    assert!(s.contains(from), "화면에서 고칠 자리를 찾지 못했어요: {from}");
    s.replace(from, to)
}

type Row = (&'static str, &'static str, For);

#[derive(PartialEq)]
enum For {
    /// 본체에 아직 없는 것이라 어디서나
    All,
    /// Mac 이 아닌 컴퓨터에서만
    Pc,
}
use For::{All, Pc};

fn fitted(rows: &[Row], s: String) -> String {
    let mac = crate::for_mac();
    rows.iter().filter(|(.., who)| *who == All || !mac).fold(s, |s, (from, to, _)| swap(s, from, to))
}

/// 첫 화면에서 뺄 것: (화면에 있는 글, 대신 넣을 글, 어디서)
const PAGE: &[Row] = &[
    // 지금 plop 은 Codex 로그인을 ChatGPT 앱에 맡기고, 본체는 브라우저로 한다
    ("id==='codex'?'ChatGPT 앱에서 로그인해 주세요':'로그인 창을 열었어요'", "'로그인 창을 열었어요'", All),
    // Mac 권한 묶음. 윈도우에는 앱마다 켜 줘야 하는 화면·파일 권한이 없다
    ("(macHere()?macpRows():'')", "''", Pc),
    // Mac 의 앱을 대신 누르는 것과 Google 계정은 한 장에 있다. 둘 다 본체에는 아직 없다
    (
        "if(['localhost','127.0.0.1','[::1]'].includes(location.hostname)) out.push(s3box('',[s3r('Mac 제어와 Google',",
        "if(0) out.push(s3box('',[s3r('Mac 제어와 Google',",
        All,
    ),
    (",['google','Google','메일 보내기·Drive']]", "]", All),
    ("if(!ga.length)ga.push(s3r('Google',", "if(0)ga.push(s3r('Google',", All),
    // 폰에서 이 컴퓨터의 화면을 보는 기능이 없어, 켜질 때마다 있는지 묻지 않는다
    ("function macViewAsk(){ if(!live||vwApp()) return; ", "function macViewAsk(){ return; ", All),
    // iPhone 앱은 아직 컴퓨터 한 대만 기억한다. Mac 과 잇던 것이 말없이 끊기지 않게 찍기 전에 알린다
    ("남에게 보이지 마세요.</small>", "남에게 보이지 마세요.</small><small>다른 컴퓨터와 잇던 iPhone 이면 그 연결은 끊겨요.</small>", Pc),
    // 여러 컴퓨터 잇기는 아직 없다. 붙이는 칸을 보이지 않는다
    ("try{ const m=mcBox(); if(m) out.push(m); }catch(_){}", "", All),
];

pub fn page(s: String) -> String {
    fitted(PAGE, s)
}

/// 처음 안내에서 바꿀 것. 까닭은 첫 화면과 같다: 권한 장, Codex 로그인, 컴퓨터 한 대만 기억하는 iPhone 앱.
const WELCOME: &[Row] = &[
    ("MARK=['ai','mac','level','phone']", "MARK=['ai','level','phone']", Pc),
    ("a.id==='codex'?t('ChatGPT 앱에서 로그인해 주세요','Sign in from the ChatGPT app'):", "", All),
    (
        "t('카메라로 비추면 연결돼요','Point its camera here to connect')",
        "t('카메라로 비추면 연결돼요.<br>다른 컴퓨터와 잇던 iPhone 이면 그 연결은 끊겨요','Point its camera here to connect.<br>If it was linked to another computer, that link ends')",
        Pc,
    ),
];

pub fn welcome(name: &str, s: String) -> String {
    match name {
        "welcome.js" => fitted(WELCOME, s),
        _ => s,
    }
}

/// 권한과 Google 계정을 다루던 장. 그 일을 하던 것이 본체에는 없어, 누를 것 없이 어디서 하는지만 적는다.
fn direct(s: String) -> String {
    let access = if crate::for_mac() {
        ("Mac 접근 권한", "plop 설정의 Mac 칸에서 켜고 볼 수 있어요.")
    } else {
        ("PC 접근 권한", "윈도우에는 plop 에 따로 켜 줄 권한이 없어요.")
    };
    let (title, google) = if crate::for_mac() {
        ("Mac 제어와 Google", "Google 계정 연결은 plop 에 아직 없어요.")
    } else {
        ("PC 제어와 Google", "Google 계정 연결은 윈도우용 plop 에 아직 없어요.")
    };
    let row = |name: &str, say: &str| format!(r#"<div class="s3r two"><div class="s3n"><b>{name}</b><small>{say}</small></div></div>"#);
    let rows = row(access.0, access.1) + &row("Google 계정", google);
    let s = swap(s, "direct-panel\"></div>", &format!(r#"direct-panel"><h1 class="s3h">{title}</h1><div class="s3x">{rows}</div></div>"#));
    let s = swap(s, "import {mount} from '/internal/direct/panel.js';\n", "");
    swap(s, "mount(document.querySelector('.direct-panel'));\n", "")
}

/// 그 밖의 화면. 폰에서 이 컴퓨터의 화면을 보는 것은 본체에 아직 없어 그 단추를 뺀다.
/// 키를 파일로 두던 옛 판은 본체에 없었다. 옮기는 장도 뺀다.
pub fn other(name: &str, s: String) -> String {
    match name {
        "direct.html" => direct(s),
        "link.html" => swap(swap(s, "el.append(c, b);", "el.append(b);"), "\nmv();\n", "\n"),
        "keys.html" => swap(swap(s, "<button data-t=\"old\">옛 파일</button>", ""), "맡기기에서 넣거나, 옛 파일에서 옮겨 주세요.", "맡기기에서 넣어 주세요."),
        _ => s,
    }
}
