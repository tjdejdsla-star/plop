//! 이 단추를 눌러도 되는가.
use super::ai::{self, Press};
use super::name::{clean, glued, has, hit, place, reads, rx, strange};
use super::page::Found;
use super::{mine, paying, No, Tab, BY_REF, BY_URL, NO_NAME};
use std::sync::LazyLock;

rx! {
    LIST = r"(?:주문|구매|결제|신청|예약|예매|등록|제출|구독|배송)\s*(?:내역|목록|조회|현황|상세|방법|수단|안내|상태|일정)(?!\s*(?:변경|삭제|취소|등록))|(?i:order (?:history|details|status)|payment methods?)";
    // 옮겨 가는 링크에 흔히 적힌 말
    GO = r"결제|구매|주문|신청|접수|예약|예매|등록|가입|공유|구독|(?i:(?<![0-9A-Za-z_])(?:buy|order|checkout|check out|apply|register|sign ?up|book|reserve|join|share|subscribe|comments?|reply|post|upload|donate)(?![0-9A-Za-z_]))";
    COMMIT = concat!(
        r"결제|구매|주문|송금|이체|충전|후원|기부|제출|신청|접수|예약|예매|등록|가입|탈퇴|해지|구독|팔로우|팔로잉|좋아요|게시|발행|공유|올리기|업로드|보내|전송|발송|답장|댓글|",
        r"삭제|지우|비우기|초기화|저장|완료|확정|확인|동의|승인|허용|수락|거절|차단|신고|투표|참여|참가|참석|지원하기|응모|초대|체험|매수|매도|판매|입금|출금|베팅|배팅|갱신|업그레이드|활성화|요청|입찰|로그아웃|연결 ?해제|발급|연장|공개|반영|배포|병합|",
        r"(?<!수량 )(?<!옵션 )(?<!정렬 )(?<!수량)(?<!옵션)변경|^\s*(?:예|네)\s*$|",
        r"(?i:(?<![0-9A-Za-z_])(?:payments?|pay|buy|trial|invite|sell|trade|bet|pledge|deposit|renew|redeem|claim|upgrade|activate|enable|request|schedule|purchase|order|checkout|check out|submit|send|post|publish|tweet|reply|comment|share|upload|delete|remove|trash|discard|erase|empty|confirm|accept|agree|",
        r"allow|authorize|approve|grant|subscribe|unsubscribe|follow|unfollow|like|join|leave|register|sign ?up|create account|book|reserve|apply|donate|transfer|withdraw|save|update|",
        r"finish|complete|done|ok|okay|yes|log ?out|sign ?out|deactivate|disable|close account|block|report|vote|bid|reset|connect|disconnect|install|uninstall|enroll|merge|release|deploy|archive|revoke)(?![0-9A-Za-z_]))",
        r"|(?i:cancel (?:order|subscription|booking|reservation|account|plan))"
    );
    // 돈이나 신청을 마무리하는 화면의 주소
    LAST = r"(?i)checkout|payment|billing|(?<![0-9A-Za-z_])pay(?![0-9A-Za-z_])|order|purchase|transfer|subscri|sign-?up|register|trial|apply|donat|reserv|booking|confirm";
    SAID = r"결제하|주문(?:을|를)?\s*(?:확정|완료|넣)|구매\s*확정|제출|게시|전송|발송|메시지.{0,6}보내|메일.{0,6}보내|삭제|지우|(?i:(?<![0-9A-Za-z_])(?:submits?|place[sd]? (?:the )?order|pays?|purchases?|publish(?:es)?|deletes?|sends?)(?![0-9A-Za-z_]))";
    SENDING = r"(?i)메시지.{0,6}보내|(?<![0-9A-Za-z_])sends?(?![0-9A-Za-z_])";
    SUBMITTING = r"(?i)제출|submits?";
    CALM = r"검색|찾기|조회|담기|장바구니|로그인|다음|이전|계속|더 ?보기|필터|(?i:(?<![0-9A-Za-z_])(?:search|next|previous|back|continue|log ?in|sign ?in|add to (?:cart|bag|basket)|filter|show|more)(?![0-9A-Za-z_]))";
    // 돈을 내는 화면에서는 거꾸로, 안전하다고 아는 이름만 누른다
    SAFE = concat!(
        r"(?i)^(?:\W*(?:뒤로(?: ?가기)?|이전(?: ?단계)?|돌아가기|닫기|접기|펼치기|더 ?보기|자세히(?: ?보기)?|검색|찾기|조회|로그인|(?:상품 ?)?수량 ?(?:늘리기|줄이기|증가|감소|더하기|빼기)?|(?:장바구니(?:에)? ?)?담기|장바구니(?:로)? ?(?:보기|가기|돌아가기)?|",
        r"(?:주소|우편 ?번호|배송지) ?(?:검색|찾기|조회|선택|입력)|(?:새|신규) ?(?:주소|배송지)(?: ?입력)?|쿠폰 ?(?:보기|조회|선택)|",
        r"(?:go )?back|previous|return to (?:cart|bag|basket|shop)|close|collapse|expand|(?:show|hide|view) (?:more|less|details|cart|bag|basket)|(?:increase|decrease|reduce)(?: item)? quantity(?: by (?:one|1))?|quantity|",
        r"search|(?:find|look ?up|enter) address(?: manually)?|add to (?:cart|bag|basket)|log ?in|sign ?in)\W*|\s*[-+−–×✕✖＋－]\s*)$"
    );
    AGREE = r"약관|동의|(?:자동|정기) ?(?:결제|구독)|(?:계정|회원) ?(?:삭제|탈퇴)|(?i:(?<![0-9A-Za-z_])(?:agree|consent|terms|accept)(?![0-9A-Za-z_]))";
    LINKUP = r"(?i)oauth|authorize|consent";
    HOLLOW = r"(?i)^\s*(?:#|javascript:|data:|$)";
    // 은행과 결제 사이트
    MONEY = concat!(
        r"(?i)은행|뱅킹|증권|카드사|신용카드|체크카드|결제|송금|bank|paypal|payment|checkout|stripe|brokerage|coinbase|binance|upbit|bithumb|toss|securities|invest|broker|trading|credit ?union|",
        r"(?:^|[.])(?:chase|schwab|fidelity|robinhood|venmo|wellsfargo|citi|capitalone|americanexpress|discover|vanguard|etrade|revolut|wise|monzo|n26|klarna|",
        r"kraken|bitget|bybit|okx|kbstar|shinhan|wooribank|hanabank|nonghyup|kebhana|kbanknow|kakaobank|ibk|kiwoom|samsungpop|miraeasset|nhqv|truefriend|",
        r"hyundaicard|lottecard|bccard|samsungcard|kginicis|inicis|nicepay|kakaopay|naverpay)\.|",
        r"(?:^|[.-])(?:pay|card|wallet)(?:[.-]|$)|(?:pay|card)\.(?:com|co\.kr|kr)$"
    );
}

/// 띄어쓰기와 기호를 모두 뺀 영어 이름(Paynow, P-a-y now)에서 찾는 말. 다른 낱말 속에 우연히 들지 않게 긴 것만 둔다
pub static GLUED: LazyLock<regex::Regex> = LazyLock::new(|| {
    regex::Regex::new(concat!(
        r"^(?:paynow|pay(?:and|with|by|for|bill|order|total|securely)|payment|(?:place|submit|confirm|complete|finish|send|make)(?:my|your|the|an?)?(?:order|payment|purchase|application|form|request|booking|reservation|registration)|",
        r"buy(?:it)?now|(?:order|book|reserve|apply|donate|register|join|submit|send|post|publish|delete)now|purchase|checkout|(?:un)?subscribe|signup|logout|signout|(?:create|close|delete)(?:my|your)?account|send(?:money|message|email)|transferfunds|placebid)"
    ))
    .unwrap()
});

/// 은행이나 결제하는 곳의 이름인가.
pub fn money(name: &str) -> bool {
    has(&MONEY, name)
}

fn left(tab: &Tab, name: &str, why: &str) -> Option<No> {
    Some(mine(tab, &format!("'{}' 누르기", clean(name, 40)), why))
}

/// AI 가 적은 설명에 마무리하는 말이 있나.
fn tells(said: &str) -> bool {
    reads(said).iter().any(|x| has(&SAID, &LIST.replace_all(x, " ")))
}

/// 어떤 이름의 칸이든 그 표시를 바꾸어도 되나.
fn tick(tab: &Tab, name: &str) -> Option<No> {
    (hit(&AGREE, name) || strange(name)).then(|| mine(tab, &format!("'{}' 표시하기", clean(name, 40)), "약관과 동의는 사용자가 직접 고른다."))
}

/// 이 자리를 눌러도 되나. 막으면 그 까닭. said 는 AI 가 적은 설명.
pub(super) fn press(tab: &mut Tab, key: &str, said: &str) -> Option<No> {
    // 어느 페이지인지 모르면 은행이나 마무리 화면인지도 모른다
    let at = place(&tab.url).filter(|_| !tab.url.is_empty());
    let (Some(got), Some(at)) = (tab.refs.get(key).cloned(), at) else { return Some(No::how(BY_REF)) };
    let named = if clean(&got.name, 40).is_empty() { "다음 단계" } else { &got.name };
    if money(&at.host) {
        return left(tab, named, "은행과 결제 사이트에서는 누르지 않는다.");
    }
    if has(&LINKUP, &at.path) {
        return left(tab, named, "계정을 다른 곳에 이어 주는 화면에서는 누르지 않는다.");
    }
    if let Some(no) = ai::hands_over(tab, &got) {
        return Some(no);
    }
    if got.field() {
        return None;
    }
    if got.pick() {
        return tick(tab, &got.name);
    }
    if ai::nameless(&got.name) {
        return Some(No::how(NO_NAME));
    }
    if let Some(way) = ai::press(tab, &got) {
        let rest = match way {
            Press::Menu => said.to_string(),
            Press::Send => SENDING.replace_all(said, " ").into_owned(),
            Press::Submit => SUBMITTING.replace_all(&SENDING.replace_all(said, " "), " ").into_owned(),
        };
        if !strange(said) && !tells(&rest) {
            if way == Press::Menu {
                tab.menu = true;
                return None;
            }
            return ai::send(tab);
        }
    }
    by_name(tab, &got, strange(said) || tells(said), &at.path, &at.query)
}

/// 이름과 화면으로 정한다. told 는 AI 의 설명이 마무리라고 했는가.
fn by_name(tab: &Tab, got: &Found, told: bool, path: &str, query: &str) -> Option<No> {
    let last = got.tail.contains("type=\"submit\"") || has(&LAST, &format!("{path}?{query}"));
    let goes = got.role == "link" && !got.href().is_some_and(|h| has(&HOLLOW, &h));
    let names = reads(&got.name);
    let odd = strange(&got.name);
    let mut way = false;
    // 읽는 법마다 따로 보고 하나라도 걸리면 누르지 않는다
    for read in &names {
        let plain = LIST.replace_all(read, " ").into_owned();
        // '주문하기' 링크: 누르면 딸린 스크립트가 돌 수 있으니 주소로만 옮겨 간다
        if goes && has(&COMMIT, &plain) && !has(&COMMIT, &GO.replace_all(&plain, " ")) {
            way = true;
            continue;
        }
        // 뜻을 모르면 마무리 화면에서는 사용자에게 남긴다
        let dim = (last || foreign(read)) && !goes && !has(&CALM, &plain);
        if told || odd || has(&COMMIT, &plain) || !goes && glued(&GLUED, &plain) || dim {
            let mut no = left(tab, &got.name, &format!("'{}' 은(는) 누르지 않는다.", clean(&got.name, 40)))?;
            // 뜻과 대상이 분명한 한 단추만 허락을 받아 대신 누를 수 있다.
            no.personal = odd || !(has(&COMMIT, &plain) || glued(&GLUED, &plain));
            return Some(no);
        }
    }
    if way || goes && names.iter().any(|x| glued(&GLUED, &LIST.replace_all(x, " "))) {
        return Some(No::how(BY_URL));
    }
    if paying(tab) && !names.iter().any(|x| SAFE.is_match(x).unwrap_or(false)) {
        return if goes { Some(No::how(BY_URL)) } else { left(tab, &got.name, "돈을 내는 화면에서는 뜻이 뚜렷한 단추만 누른다.") };
    }
    None
}

/// 한글도 영어도 아닌 글자가 들었나.
fn foreign(s: &str) -> bool {
    s.chars().any(|c| !c.is_ascii() && c.is_alphabetic() && !matches!(c, '가'..='힣' | 'ㄱ'..='ㅎ' | 'ㅏ'..='ㅣ'))
}
