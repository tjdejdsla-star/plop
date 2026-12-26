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
    ("'앱 조작 권한 · Chrome 연결 · Gmail 발송 · Drive 업로드'", "'Gmail 발송 · Drive 업로드'", Pc),
    // 따로 띄워 두던 옛 화면 서비스(asks.json)는 본체와 함께 오지 않는다. 있는지 묻지 않는다
    ("function mwWant(){ return live&&", "function mwWant(){ return false&&", All),
    // 설정 찾기에서도 Mac 의 줄을 뺀다. 눌러도 갈 줄이 없다
    (
        "['mac','손쉬운 사용','권한 접근성 기기 제어 오버라이드 mac'],['mac','화면 기록','권한 화면 보기 mac'],['mac','자동화','권한 mac'],['mac','파일 및 폴더','권한 디스크 데스크탑 문서 다운로드 mac'],",
        "",
        Pc,
    ),
    // 켜지 못한 까닭(옛 Claude Code)을 알면 그대로 말한다
    ("  }catch{\n    wToast('연결 설정을 확인하지 못했어요. 잠시 후 다시 시도해 주세요.');", "  }catch(e){\n    wToast(e.plop?e.message:'연결 설정을 확인하지 못했어요. 잠시 후 다시 시도해 주세요.');", All),
    // iPhone 앱은 아직 컴퓨터 한 대만 기억한다. Mac 과 잇던 것이 말없이 끊기지 않게 찍기 전에 알린다
    ("남에게 보이지 마세요.</small>", "남에게 보이지 마세요.</small><small>다른 컴퓨터와 잇던 iPhone 이면 그 연결은 끊겨요.</small>", Pc),
    // 달라진 것 가운데 Mac 의 이야기: 윈도우는 설치 창이 따로 있고, 켜 줄 권한이 없다
    ("'설치부터 첫 설정까지 창 하나에서 끝나요','Mac 권한을 쓰고 있었다면 설정 > Mac 에서 한 번 더 켜 주세요',", "", Pc),
    // 이 판에서 달라진 것
    (
        "var HP_CHG={",
        "var HP_CHG={'1.22.0':{d:'12월 26일',l:['Super 로 맡긴 일은 하는 동안 묻지 않고, 다 한 뒤 한 번만 여쭤요','로그인해 둔 Chrome 을 Super 로 맡긴 일이 직접 다뤄요','터미널에서 켠 AI 의 권한 물음에도 plop 이 대신 답해요','설정을 자주 쓰는 차례로 다시 묶었어요','결과 카드에서 다음에 할 일이 맨 아래 단추 둘로 모여요','하는 중인 일도 끝난 일과 같은 표로 어디까지 했는지 보여요','큰 일은 시작하기 전에 다른 AI 와 계획을 한 번 더 살펴요','인터넷이나 사진을 볼 AI 가 없으면 지어내지 않고 알려 줘요']},",
        Pc,
    ),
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
/// Chrome 확장을 잇는 칸은 부르지 않는다: 윈도우에는 아직 그 확장을 둘 자리가 없다(core 의 chrome/folder.rs).
fn google(s: String) -> String {
    const FROM: &str = "<h2 class=\"s3t\">Mac 접근 권한</h2>";
    const TO: &str = "<h2 class=\"s3th\"><span>Google 계정</span>";
    const CHROME: &str = "import(root+'/chrome.js').then(m=>{if(!disposed)leaveChrome=m.mount(el('chrome'));}).catch(()=>{});";
    let s = swap(s, CHROME, "");
    let s = swap(s, "<h1 class=\"s3h\">Mac 제어와 Google</h1>", "<h1 class=\"s3h\">Google 계정</h1>");
    let s = swap(s, FROM, &format!("<div hidden>\n{FROM}"));
    swap(s, TO, "</div>\n<h2 class=\"s3th\"><span>연결한 계정</span>")
}

/// 폰의 브라우저로 이 컴퓨터를 보는 화면. 윈도우에서는 화면 공유가 아니라 plop 이 내주고, 계정 암호가 아니라 plop 이 만든 암호를 묻는다.
const VIEWER: &[Row] = &[
    (
        "'Mac 의 화면 공유가 꺼져 있어요', 'Mac 에서 시스템 설정 > 일반 > 공유를 열고 ‘화면 공유’를 켜 주세요. 한 번만 켜 두면 돼요.'",
        "'PC 의 화면 보기가 꺼져 있어요', 'PC 의 plop 에서 설정 > PC > 기기를 열고 화면 보기를 켜 주세요. 한 번만 켜 두면 돼요.'",
        Pc,
    ),
    ("'Mac 의 plop 에서 폰 연결을 열고 이 기기의 화면 보기를 켜 주세요.'", "'PC 의 plop 에서 설정 > PC > 기기를 열고 이 기기의 화면 보기를 켜 주세요.'", Pc),
    (
        "'폰과 Mac 에서 Tailscale 을 켜고 plop 앱에서 열어 주세요. 브라우저로 연 plop 에서는 볼 수 없어요.'",
        "'PC 의 plop 에서 설정 > PC > 기기를 열고 집 밖에서도 화면 보기를 켜면 밖에서도 볼 수 있어요.'",
        Pc,
    ),
    ("['밖에서는 Tailscale 로 볼 수 있어요',", "['집 밖에서는 아직 볼 수 없어요',", Pc),
    ("creds.username = el.user.value.trim();", "creds.username = 'plop';", Pc), // 이름은 보지 않지만 약속이 자리를 비우지 못하게 한다
    ("el.userRow.hidden = !needUser;", "el.userRow.hidden = true;", Pc),
    ("needUser ? 'Mac 암호' : '화면 공유 암호'", "'화면 보기 암호'", Pc),
    (
        "needUser ? 'Mac 에 로그인할 때 쓰는 이름과 암호예요.' : 'Mac 의 화면 공유에 정해 둔 암호예요.'",
        "'PC 의 plop 에서 설정 > PC > 기기에 보이는 숫자 여덟 자리예요.'",
        Pc,
    ),
    ("화면 공유가 켜져 있는지 확인해 주세요.", "화면 보기가 켜져 있는지 확인해 주세요.", Pc),
];

pub fn viewer(name: &str, s: String) -> String {
    match name {
        "app.js" => fitted(VIEWER, s),
        "index.html" if !crate::for_mac() => swap(s, "type=\"password\"", "type=\"password\" inputmode=\"numeric\""),
        _ => s,
    }
}

/// 그 밖의 화면. 기기 장의 "화면 보기"는 여기 적힌 것과 켜는 자리가 달라 윈도우에서는 가린다.
/// 키를 파일로 두던 옛 판은 본체에 없었다. 옮기는 장도 뺀다.
pub fn other(name: &str, s: String) -> String {
    match name {
        "direct.html" if !crate::for_mac() => swap(s, "<title>Mac 제어와 Google · plop</title>", "<title>Google 계정 · plop</title>"),
        "direct_panel.js" if !crate::for_mac() => google(s),
        "link.html" if !crate::for_mac() => swap(s, "\nmv();\n", "\n"),
        "keys.html" => swap(swap(s, "<button data-t=\"old\">옛 파일</button>", ""), "맡기기에서 넣거나, 옛 파일에서 옮겨 주세요.", "맡기기에서 넣어 주세요."),
        _ => s,
    }
}
