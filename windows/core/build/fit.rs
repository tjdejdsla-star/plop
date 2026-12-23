//! Mac 판과 한 벌인 화면에서 윈도우에 없는 것을 뺀다. 바꿀 자리가 사라지면 짓기를 멈춰 알린다.

fn swap(s: String, from: &str, to: &str) -> String {
    assert!(s.contains(from), "화면에서 고칠 자리를 찾지 못했어요: {from}");
    s.replace(from, to)
}

/// 첫 화면에서 뺄 것: (화면에 있는 글, 대신 넣을 글)
const PAGE: &[(&str, &str)] = &[
    // Codex 로그인은 Mac 에서는 ChatGPT 앱으로, 윈도우에서는 브라우저로 한다
    ("id==='codex'?'ChatGPT 앱에서 로그인해 주세요':'로그인 창을 열었어요'", "'로그인 창을 열었어요'"),
    // Mac 권한 묶음. 윈도우에는 앱마다 켜 줘야 하는 화면·파일 권한이 없다
    ("(macHere()?macpRows():'')", "''"),
    // Mac 의 앱을 누르는 권한과 Google 계정은 한 장에 있다. 둘 다 윈도우에는 아직 없다
    (
        "if(['localhost','127.0.0.1','[::1]'].includes(location.hostname)) out.push(s3box('',[s3r('Mac 제어와 Google',",
        "if(0) out.push(s3box('',[s3r('Mac 제어와 Google',",
    ),
    (",['google','Google','메일 보내기·Drive']]", "]"),
    ("if(!ga.length)ga.push(s3r('Google',", "if(0)ga.push(s3r('Google',"),
    // 키로 쓰는 계정은 몸통이 아직 받지 않는다(engines/accounts.rs). 붙여 넣고 나서야 안 된다고 하지 않게 고르는 칸을 뺀다
    ("const accountByKey=true;", "const accountByKey=false;"),
    // 위에서 뺀 줄이 설정 찾기에 나오지 않게. 눌러도 갈 줄이 없다
    ("['eng','Google','gmail drive 메일 구글'],", ""),
    (
        "['mac','손쉬운 사용','권한 접근성 기기 제어 오버라이드 mac'],['mac','화면 기록','권한 화면 보기 mac'],['mac','자동화','권한 mac'],['mac','파일 및 폴더','권한 디스크 데스크탑 문서 다운로드 mac'],",
        "",
    ),
    // 이 PC 의 화면을 보는 기능이 없어, 켜질 때마다도 내 차례를 열 때마다도 있는지 묻지 않는다
    ("function macViewAsk(){ if(!live||vwApp()) return; ", "function macViewAsk(){ return; "),
    ("function mwWant(){ return live&&", "function mwWant(){ return false&&"),
    // iPhone 앱은 아직 컴퓨터 한 대만 기억한다. Mac 과 잇던 것이 말없이 끊기지 않게 찍기 전에 알린다
    ("남에게 보이지 마세요.</small>", "남에게 보이지 마세요.</small><small>다른 컴퓨터와 잇던 iPhone 이면 그 연결은 끊겨요.</small>"),
    // 여러 PC 잇기는 윈도우에 아직 없다. 붙이는 칸을 보이지 않는다
    ("try{ const m=mcBox(); if(m) out.push(m); }catch(_){}", ""),
    // 달라진 것 가운데 Mac 의 이야기: 윈도우는 설치 창이 따로 있고, 켜 줄 권한이 없다
    ("'설치부터 첫 설정까지 창 하나에서 끝나요','Mac 권한을 쓰고 있었다면 설정 > Mac 에서 한 번 더 켜 주세요',", ""),
];

pub fn page(s: String) -> String {
    PAGE.iter().fold(s, |s, (from, to)| swap(s, from, to))
}

/// 처음 안내에서 바꿀 것. 까닭은 첫 화면과 같다: 권한 장, Codex 로그인, 컴퓨터 한 대만 기억하는 iPhone 앱.
const WELCOME: &[(&str, &str)] = &[
    ("MARK=['ai','mac','level','phone']", "MARK=['ai','level','phone']"),
    ("a.id==='codex'?t('ChatGPT 앱에서 로그인해 주세요','Sign in from the ChatGPT app'):", ""),
    (
        "t('카메라로 비추면 연결돼요','Point its camera here to connect')",
        "t('카메라로 비추면 연결돼요.<br>다른 컴퓨터와 잇던 iPhone 이면 그 연결은 끊겨요','Point its camera here to connect.<br>If it was linked to another computer, that link ends')",
    ),
];

pub fn welcome(name: &str, s: String) -> String {
    match name {
        "welcome.js" => WELCOME.iter().fold(s, |s, (from, to)| swap(s, from, to)),
        _ => s,
    }
}

/// Mac 권한과 Google 계정을 다루던 장. 둘 다 윈도우에는 없어, 누를 것 없이 그렇다고만 적는다.
fn direct(s: String) -> String {
    let row = |name: &str, say: &str| format!(r#"<div class="s3r two"><div class="s3n"><b>{name}</b><small>{say}</small></div></div>"#);
    let rows = row("PC 접근 권한", "윈도우에는 plop 에 따로 켜 줄 권한이 없어요.") + &row("Google 계정", "Google 계정 연결은 윈도우용 plop 에 아직 없어요.");
    let s = swap(s, "direct-panel\"></div>", &format!(r#"direct-panel"><h1 class="s3h">PC 제어와 Google</h1><div class="s3x">{rows}</div></div>"#));
    let s = swap(s, "import {mount} from '/internal/direct/panel.js';\n", "");
    swap(s, "mount(document.querySelector('.direct-panel'));\n", "")
}

/// 그 밖의 화면. 폰에서 이 PC 의 화면을 보는 것은 윈도우에 아직 없어 그 단추를 뺀다.
/// 키를 파일로 두던 옛 판은 윈도우에 없었다. 옮기는 장도 뺀다.
pub fn other(name: &str, s: String) -> String {
    match name {
        "direct.html" => direct(s),
        "link.html" => swap(swap(s, "el.append(c, b);", "el.append(b);"), "\nmv();\n", "\n"),
        "keys.html" => swap(swap(s, "<button data-t=\"old\">옛 파일</button>", ""), "맡기기에서 넣거나, 옛 파일에서 옮겨 주세요.", "맡기기에서 넣어 주세요."),
        _ => s,
    }
}
