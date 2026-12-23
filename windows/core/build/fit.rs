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
    // Mac 의 앱을 누르는 권한과 Google 계정이 함께 있던 장. 윈도우에서는 Google 계정만 다룬다
    ("s3r('Mac 제어와 Google',", "s3r('Google 계정',", Pc),
    ("'앱 조작 권한 · Gmail 발송 · Drive 업로드'", "'Gmail 발송 · Drive 업로드'", Pc),
    ("설정 › Mac 제어와 Google 에 Google Cloud 앱을", "설정의 Google 계정에 Google Cloud 앱을", Pc),
    // 폰에서 이 컴퓨터의 화면을 보는 기능이 없어, 켜질 때마다도 내 차례를 열 때마다도 있는지 묻지 않는다
    ("function macViewAsk(){ if(!live||vwApp()) return; ", "function macViewAsk(){ return; ", All),
    ("function mwWant(){ return live&&", "function mwWant(){ return false&&", All),
    // 설정 찾기에서도 Mac 의 줄을 뺀다. 눌러도 갈 줄이 없다
    (
        "['mac','손쉬운 사용','권한 접근성 기기 제어 오버라이드 mac'],['mac','화면 기록','권한 화면 보기 mac'],['mac','자동화','권한 mac'],['mac','파일 및 폴더','권한 디스크 데스크탑 문서 다운로드 mac'],",
        "",
        Pc,
    ),
    // iPhone 앱은 아직 컴퓨터 한 대만 기억한다. Mac 과 잇던 것이 말없이 끊기지 않게 찍기 전에 알린다
    ("남에게 보이지 마세요.</small>", "남에게 보이지 마세요.</small><small>다른 컴퓨터와 잇던 iPhone 이면 그 연결은 끊겨요.</small>", Pc),
    // 여러 컴퓨터 잇기는 아직 없다. 붙이는 칸을 보이지 않는다
    ("try{ const m=mcBox(); if(m) out.push(m); }catch(_){}", "", All),
    // 달라진 것 가운데 Mac 의 이야기: 윈도우는 설치 창이 따로 있고, 켜 줄 권한이 없다
    ("'설치부터 첫 설정까지 창 하나에서 끝나요','Mac 권한을 쓰고 있었다면 설정 > Mac 에서 한 번 더 켜 주세요',", "", Pc),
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

/// Mac 권한과 Google 계정을 다루던 장에서 권한 쪽을 가린다. 그 칸들을 고쳐 적는 코드가 있어 없애지는 않는다.
fn google(s: String) -> String {
    const FROM: &str = "<h2 class=\"s3t\">Mac 접근 권한</h2>";
    const TO: &str = "<h2 class=\"s3th\"><span>Google 계정</span>";
    let s = swap(s, "<h1 class=\"s3h\">Mac 제어와 Google</h1>", "<h1 class=\"s3h\">Google 계정</h1>");
    let s = swap(s, FROM, &format!("<div hidden>\n{FROM}"));
    swap(s, TO, "</div>\n<h2 class=\"s3th\"><span>연결한 계정</span>")
}

/// 그 밖의 화면. 폰에서 이 컴퓨터의 화면을 보는 것은 본체에 아직 없어 그 단추를 뺀다.
/// 키를 파일로 두던 옛 판은 본체에 없었다. 옮기는 장도 뺀다.
pub fn other(name: &str, s: String) -> String {
    match name {
        "direct.html" if !crate::for_mac() => swap(s, "<title>Mac 제어와 Google · plop</title>", "<title>Google 계정 · plop</title>"),
        "direct_panel.js" if !crate::for_mac() => google(s),
        "link.html" => swap(swap(s, "el.append(c, b);", "el.append(b);"), "\nmv();\n", "\n"),
        "keys.html" => swap(swap(s, "<button data-t=\"old\">옛 파일</button>", ""), "맡기기에서 넣거나, 옛 파일에서 옮겨 주세요.", "맡기기에서 넣어 주세요."),
        _ => s,
    }
}
