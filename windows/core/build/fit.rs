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
    /// Mac 에서만
    Mac,
}
use For::{All, Mac, Pc};

fn fitted(rows: &[Row], s: String) -> String {
    let mac = crate::for_mac();
    rows.iter().filter(|(.., who)| *who == All || (*who == Mac) == mac).fold(s, |s, (from, to, _)| swap(s, from, to))
}

/// 첫 화면에서 뺄 것: (화면에 있는 글, 대신 넣을 글, 어디서)
const PAGE: &[Row] = &[
    // 지금 plop 은 Codex 로그인을 ChatGPT 앱에 맡기고, 본체는 브라우저로 한다
    ("id==='codex'?'ChatGPT 앱에서 로그인해 주세요':'로그인 창을 열었어요'", "'로그인 창을 열었어요'", All),
    // Mac 권한 묶음. 윈도우에는 앱마다 켜 줘야 하는 화면·파일 권한이 없다
    ("(macHere()?macpRows():'')", "''", Pc),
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
        "var HP_CHG={'1.22.2':{d:'12월 29일',l:['프로젝트 대화 옆에서 스레드별 진행 상황과 새 결과를 볼 수 있어요','대화 속 표가 읽기 쉬워지고, 회색 이름표를 누르면 그 스레드가 열려요','내 차례에서 시안을 나란히 보고, 덧붙일 말과 다시 만들기를 답장 자리에서 써요','고르지 않고 마치려면 넘어가기를 눌러요','하는 중에는 과정이 펼쳐지고, 끝나면 결과가 보여요','한글 문서의 원래 양식을 살려 내용을 고치고 첫 쪽을 대화에서 봐요','메모를 저장해도 읽던 글이 그대로 남아 다음 자료로 이어 볼 수 있어요','처음 보는 결과는 첫 줄부터, 이미 읽은 대화는 마지막부터 보여요','처음 설정할 때 메모를 미리 찾아올지 고르고, 그림은 원할 때만 켤 수 있어요','전후 사진이 여러 쌍이면 제목을 골라 한 쌍씩 비교해요','답장 칸에 다음 말이 연한 회색으로 보여요','실행 전에 한 번 더 확인할 일을 더 꼼꼼히 살펴요']},'1.22.1':{d:'12월 27일',l:['메모가 찾아온 것, 저장한 것, 적용한 것으로 나뉘어요','미리보기에서 고칠 곳을 누르고 그 자리에서 바로 부탁할 수 있어요','모델과 노력 막대를 밀면 점마다 물방울 소리가 나고, 완주에 닿으면 완주 소리가 나요','사진이 딸린 답은 글과 카드가 먼저 나오고, 사진은 찾는 대로 채워져요','보낸 말이 대화에 바로 보이고, 답이 담긴 물방울이 답의 길이에 맞게 커지고 작아져요','크게 보던 사진을 닫은 뒤 가끔 화면이 눌리지 않던 것을 고쳤어요','밝은 화면과 어두운 화면에서 잘 안 보이던 글과 스위치가 또렷해졌어요']},",
        Pc,
    ),
    // 판 번호와 나온 날이 달라 Mac 의 것은 따로 적는다
    (
        "var HP_CHG={",
        "var HP_CHG={'1.22.2':{d:'12월 29일',l:['프로젝트 대화 옆에서 스레드별 진행 상황과 새 결과를 볼 수 있어요','대화 속 표가 읽기 쉬워지고, 회색 이름표를 누르면 그 스레드가 열려요','메모가 찾아온 것, 저장한 것, 적용한 것으로 나뉘어요','결과의 미리보기에 고칠 곳을 찍고 그 자리에서 부탁해요','쓰던 Chrome 을 연결하면 보던 페이지를 바로 맡길 수 있어요','내 차례에서 시안을 나란히 보고, 덧붙일 말과 다시 만들기를 답장 자리에서 써요','고르지 않고 마치려면 넘어가기를 눌러요','하는 중에는 과정이 펼쳐지고, 끝나면 결과가 보여요','한글 문서의 원래 양식을 살려 내용을 고치고 첫 쪽을 대화에서 봐요','메모를 저장해도 읽던 글이 그대로 남아 다음 자료로 이어 볼 수 있어요','처음 보는 결과는 첫 줄부터, 이미 읽은 대화는 마지막부터 보여요','처음 설정할 때 메모를 미리 찾아올지 고르고, 그림은 원할 때만 켤 수 있어요','전후 사진이 여러 쌍이면 제목을 골라 한 쌍씩 비교해요','답장 칸에 다음 말이 연한 회색으로 보여요','실행 전에 한 번 더 확인할 일을 더 꼼꼼히 살펴요']},",
        Mac,
    ),
];

pub fn page(s: String) -> String {
    fitted(PAGE, s)
}

/// 처음 안내에서 바꿀 것. 까닭은 첫 화면과 같다: 권한 장, Codex 로그인, 컴퓨터 한 대만 기억하는 iPhone 앱.
const WELCOME: &[Row] = &[
    ("MARK=['ai','mac','chrome','level','phone']", "MARK=['ai','level','phone']", Pc),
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
        "link.html" if !crate::for_mac() => swap(s, "\nmv();\n", "\n"),
        "keys.html" => swap(swap(s, "<button data-t=\"old\">옛 파일</button>", ""), "맡기기에서 넣거나, 옛 파일에서 옮겨 주세요.", "맡기기에서 넣어 주세요."),
        _ => s,
    }
}
