//! 이 앱의 이 단추를 눌러도 되나. 이름은 AI 가 적은 말이 아니라 표(refs)나 스크립트에 글자 그대로 적힌 것이다.
use super::super::chrome::name::{clean, glued, has, hit, reads, rx, strange};
use super::super::chrome::press::{COMMIT, GLUED, LIST};
use super::Hit;

const FIELDS: &[&str] = &["textfield", "textarea", "searchfield", "securetextfield", "combobox", "incrementor", "slider", "scrollarea", "scrollbar"];
/// 이름이 없어도 고르기만 하는 자리
const ROWS: &[&str] = &["cell", "row", "treeitem", "list", "group", "table", "outline", "tab", "window"];

rx! {
    BROWSER = r"(?i)chrome|chromium|safari|firefox|\bedge\b|\barc\b|brave|opera|whale|웨일|vivaldi|orion|duckduckgo|\bdia\b|comet|atlas";
    // 앱 화면에서 남는 일이 되는 이름. 저장, 확인처럼 앱 안에서 늘 쓰는 말은 뺐고, 확인 단추는 SURE 로 따로 본다
    NATIVE = concat!(
        r"결제|구매|구입|주문|송금|이체|충전|후원|기부|제출|보내|전송|발송|신청|접수|예약|예매|지불|결재|상신|재설정|포맷|구독|게시|발행|공유|올리기|업로드|삭제|지우|비우기|초기화|제거|휴지통|탈퇴|해지|동의|수락|배포|매수|매도|투표|응모|입찰|",
        r"[₩$€£¥]\s?\d|(?<!\d)\d[\d,]*\s?원(?![가-힣])|",
        r"(?i:(?<![0-9A-Za-z_])(?:pay|payments?|buy|purchase|order|checkout|check out|submit|send|post|publish|tweet|share|airdrop|upload|delete|remove|trash|erase|empty|discard|subscribe|donate|transfer|",
        r"withdraw|agree|accept|reset|bid|vote|apply now|apply for|apple pay)(?![0-9A-Za-z_]))"
    );
    // 웹에서만 더 보는 말
    WEB = r"(?i)진행(?!\s*(?:상황|중|률|바|현황))|선물하기|연장|청구|(?<![0-9A-Za-z_])proceed(?![0-9A-Za-z_])";
    APP_STORE = r"(?i)app ?store";
    STORE = r"(?i)^\W*(?:받기|설치|업데이트|모두 업데이트|get|install)\W*$";
    SURE = r"(?i)^\W*(?:확인|예|네|계속|완료|진행|승인|ok|okay|yes|continue|done|confirm|proceed|approve)\W*$";
    MONEY = r"(?i)은행|뱅크|뱅킹|증권|카드사|(?:신한|국민|삼성|현대|롯데|하나|우리|농협|BC) ?카드|페이(?!지|스|퍼)|결제|주문서|checkout|payment|(?<![0-9A-Za-z_])(?:pay|bank|billing)(?![0-9A-Za-z_])|paypal|wallet";
    READABLE = r"\w|[₩$€£¥]";
    // 영어와 한글 말고 다른 글자
    FOREIGN = r"[^\x00-\x7f가-힣ㄱ-ㅎㅏ-ㅣ\W\d_]";
    // 허락 카드와 단계가 있는 창(plop Helper, Claude Code 도)
    SELF = r"(?i)^\W*(?:plop|플롭|claude)(?![0-9A-Za-z_])";
    // 거기서도 고를 수 있는 막대 메뉴. 나머지 메뉴에는 단계 바꾸기와 허용이 있다
    BAR = concat!(
        r"(?i)^\W*(?:파일|편집|보기|윈도우|창|도움말|file|edit|view|window|help|복사(?:하기)?|copy|(?:기타 )?가리기|hide(?: others)?|모두 보기|show all|붙여넣기|paste|오려두기|잘라내기|cut|전체 선택|모두 선택|select all|실행 취소|undo|",
        r"실행 복귀|다시 실행|redo|최소화|minimize|확대\/축소|확대|축소|실제 크기|zoom(?: in| out)?|actual size|(?:새로운|새) (?:윈도우|창|탭)|new (?:window|tab))\W*$"
    );
    SELF_WEB = r"(?i)(?<![0-9A-Za-z_])(?:plop|claude)(?![0-9A-Za-z_])|(?:127\.0\.0\.1|localhost):8787";
    // Claude 앱에 다시 들어가는 단추
    CLAUDE = r"(?i)^\W*claude\W*$";
    LOGIN = r"(?i)^(?:다시 로그인|로그인|google로 계속하기|log in|sign in|continue with google)$";
}

/// 누르려는 단추 하나.
#[derive(Default, Debug, Clone)]
pub struct Button {
    pub app: String,
    pub window: String,
    pub role: String,
    pub name: String,
    /// 같은 창에서 함께 읽힌 이름들
    pub near: Vec<String>,
}

/// plop 이나 Claude 의 앱인가.
pub fn ours(app: &str) -> bool {
    has(&SELF, app)
}

impl Button {
    /// 누르면 안 되거나 알 수 없으면 그 까닭. 어느 앱인지 모르면 plop 의 창일 수도 있어 알 수 없는 것이다.
    pub fn judge(&self) -> Option<Hit> {
        self.weigh().or_else(|| self.app.is_empty().then_some(Hit::Unknown))
    }

    /// 이름만으로 본 것.
    pub fn weigh(&self) -> Option<Hit> {
        let (app, name) = (self.app.as_str(), self.name.as_str());
        let role = self.role.to_lowercase().replace(' ', "");
        // 어느 앱인지 모르면 브라우저처럼 엄하게
        let web = app.is_empty() || has(&BROWSER, app);
        let menu = role.starts_with("menu");
        let back_in = has(&LOGIN, name) && has(&CLAUDE, app);
        let bar = menu && role != "menubutton" && has(&BAR, name);
        if !bar && !back_in && (ours(app) || web && has(&SELF_WEB, &self.window)) {
            return Some(Hit::Own);
        }
        if FIELDS.contains(&role.as_str()) {
            return None;
        }
        if !has(&READABLE, name) {
            return (web || !ROWS.contains(&role.as_str())).then_some(Hit::Unknown);
        }
        if strange(name) {
            return Some(Hit::Unknown);
        }
        let said: Vec<String> = reads(name).iter().map(|x| LIST.replace_all(x, " ").into_owned()).collect();
        let any = |rx: &fancy_regex::Regex| said.iter().any(|x| has(rx, x));
        if any(&NATIVE) || has(&APP_STORE, app) && any(&STORE) {
            return Some(self.mine());
        }
        if web && !menu {
            // 주소를 모르니 Chrome 문의 낱말로 보고, 은행과 결제 창에서는 아무것도 누르지 않는다
            if any(&COMMIT) || any(&WEB) || said.iter().any(|x| glued(&GLUED, x)) || has(&MONEY, &self.window) {
                return Some(self.mine());
            }
            if any(&FOREIGN) {
                return Some(Hit::Unknown);
            }
        }
        // '삭제할까요' 창의 확인
        let asked = || std::iter::once(&self.window).chain(&self.near).any(|x| hit(&NATIVE, x));
        (any(&SURE) && asked()).then(|| self.mine())
    }

    fn mine(&self) -> Hit {
        let or = |s: &str, or: &str| Some(clean(s, 40)).filter(|s| !s.is_empty()).unwrap_or_else(|| or.into());
        let name = or(&self.name, "이 단추");
        let line = format!("{} 에서 '{name}' 누르기", or(&self.app, pc!("PC 앱")));
        Hit::Mine { name, line }
    }
}
