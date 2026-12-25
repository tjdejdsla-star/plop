//! 로그인 화면을 보고 누른다: 칸과 단추를 찾고, 브라우저가 내민 계정이 하나면 채우게 하고, 단추를 누르고, 넘어갔는지 본다.
use super::*;
use std::time::Instant;

rx!(LOGIN, r"(?i)^(?:로그인(?:하기)?|sign ?in|log ?in|login)$");
rx!(NEXT, r"(?i)^(?:계속(?:하기)?|다음|continue|next)$");
// 내민 목록에서 계정이 아닌 줄
rx!(
    OTHER,
    r"(?i)관리|다른|모든|설정|생성|제안|강력|새 (?:암호|비밀번호)|패스키|QR|신용카드|없음|manage|other|all |settings|suggest|strong|generate|passkey|card"
);
rx!(
    SIGNUP,
    r"(?i)회원 ?가입|가입하기|계정 ?(?:만들|생성)|(?:암호|비밀번호)를? ?(?:재설정|변경|바꾸|찾기|잊)|새 (?:암호|비밀번호)|sign[ -]?up|register|registration|create (?:an? |your )?(?:\w+ )?account|(?:reset|change|forgot|new|update)[ _-]?(?:your )?password"
);
rx!(
    SIGNUP_URL,
    r"(?i)sign-?_?up|regist(?:er|ration)|/join\b|create-?_?account|(?:reset|change|forgot|new|update)-?_?(?:password|pw)|password/(?:reset|change|new|edit)|(?:password|pw)-?_?(?:reset|change)"
);

pub(super) struct Done {
    pub host: String,
    /// 누른 단추들
    pub steps: Vec<String>,
    /// 로그인 화면이 아직 그대로인가
    pub left: bool,
}

/// 로그인 화면에서 쓸 것만. 칸마다 그것이 든 웹 화면의 주소를 붙여 둔다.
struct Sight<N> {
    url: String,
    secret: Vec<(N, String)>,
    text: Vec<(N, String)>,
    buttons: Vec<(N, String, String)>,
    money: bool,
    signup: bool,
}

struct Walk<N> {
    got: Sight<N>,
    /// 더 볼 칸 수
    room: usize,
    end: Instant,
}

fn name<N: Node>(n: &N) -> String {
    Some(n.tag("AXTitle")).filter(|t| !t.is_empty()).unwrap_or_else(|| n.tag("AXDescription"))
}

impl<N: Node> Walk<N> {
    fn go(&mut self, node: &N, web: &str, depth: usize) {
        if self.room == 0 || depth > 60 || Instant::now() > self.end {
            return;
        }
        self.room -= 1;
        let role = node.tag("AXRole");
        if role == "AXMenuBar" {
            return;
        }
        let own = if role == "AXWebArea" { node.url() } else { String::new() };
        let web = if own.is_empty() { web } else { &own };
        if !web.is_empty() {
            self.keep(node, &role, web);
        }
        node.kids().iter().for_each(|k| self.go(k, web, depth + 1));
    }

    fn keep(&mut self, node: &N, role: &str, web: &str) {
        let got = &mut self.got;
        if got.url.is_empty() {
            got.url = web.into();
        }
        match role {
            // 가입은 제목만 본다. 로그인 화면에도 '가입하기' 링크는 있다
            "AXHeading" | "AXWebArea" => {
                let said = name(node);
                got.money |= money(&said);
                got.signup |= SIGNUP.is_match(&said);
            }
            _ if role == "AXSecureTextField" || node.tag("AXSubrole") == "AXSecureTextField" => got.secret.push((node.clone(), web.into())),
            "AXTextField" | "AXComboBox" => got.text.push((node.clone(), web.into())),
            "AXButton" => {
                let said = name(node);
                if LOGIN.is_match(&said) || NEXT.is_match(&said) {
                    got.buttons.push((node.clone(), web.into(), said));
                }
            }
            _ => {}
        }
    }
}

fn look<N: Node>(window: &N) -> Sight<N> {
    let got = Sight { url: String::new(), secret: vec![], text: vec![], buttons: vec![], money: false, signup: false };
    let mut w = Walk { got, room: 6000, end: Instant::now() + Duration::from_secs(6) };
    w.go(window, "", 0);
    w.got
}

/// 브라우저가 내민 저장된 계정들: 웹 화면 밖에 뜬 목록만. 줄과 그것을 담은 것들을 안쪽부터.
fn offers<B: Browser>(b: &B) -> Result<Vec<Vec<B::At>>, Why> {
    fn visit<N: Node>(node: &N, window: &N, inside: bool, up: &[N], out: &mut Vec<Vec<N>>) {
        let role = node.tag("AXRole");
        if up.len() > 30 || ["AXWebArea", "AXMenuBar", "AXToolbar", "AXTabGroup"].contains(&role.as_str()) {
            return;
        }
        let apart = role == "AXWindow" && node.tag("AXSubrole") != "AXStandardWindow" && !node.same(window);
        let inside = inside || apart || ["AXMenu", "AXPopover"].contains(&role.as_str());
        // Chrome 은 줄마다 글자(AXStaticText)만 이름을 갖는다
        if inside && ["AXMenuItem", "AXButton", "AXCell", "AXRow", "AXOption", "AXStaticText"].contains(&role.as_str()) {
            let said = Some(name(node)).filter(|n| !n.is_empty() || role != "AXStaticText").unwrap_or_else(|| node.tag("AXValue"));
            if !said.is_empty() {
                if !OTHER.is_match(&said) {
                    out.push(std::iter::once(node).chain(up.iter().rev().take(3)).cloned().collect());
                }
                return;
            }
        }
        let way: Vec<N> = up.iter().chain([node]).cloned().collect();
        node.kids().iter().for_each(|k| visit(k, window, inside, &way, out));
    }
    let mut out = vec![];
    visit(&b.whole(), &b.front()?, false, &[], &mut out);
    Ok(out)
}

/// 될 때까지 조금씩 쉬며 본다.
fn wait<B: Browser, T>(b: &B, seconds: f64, mut look: impl FnMut() -> Result<Option<T>, Why>) -> Result<Option<T>, Why> {
    const STEP: f64 = 0.25;
    for _ in 0..(seconds / STEP) as usize {
        if let Some(v) = look()? {
            return Ok(Some(v));
        }
        b.rest(Duration::from_secs_f64(STEP));
    }
    Ok(None)
}

/// 브라우저가 저장된 계정을 채우게 한다. 이미 찼으면 그대로 둔다.
fn fill<B: Browser>(b: &B, field: &B::At, others: &[B::At]) -> Result<(), Why> {
    let done = || Ok((field.filled() > 0).then_some(()));
    if done()?.is_some() {
        return Ok(());
    }
    for at in std::iter::once(field).chain(others) {
        at.focus();
        at.press();
        if wait(b, 1.5, done)?.is_some() {
            return Ok(());
        }
        let list = |b: &B| offers(b).map(|got| Some(got).filter(|g| !g.is_empty()));
        let got = match list(b)? {
            Some(got) => got,
            None => {
                b.down();
                wait(b, 2.0, || list(b))?.unwrap_or_default()
            }
        };
        let [one] = &got[..] else {
            if got.is_empty() {
                continue;
            }
            return stop("저장된 계정이 여러 개라 어느 것인지 직접 골라 주세요.");
        };
        b.rest(Duration::from_secs(1)); // 막 뜬 목록을 바로 누르면 브라우저가 못 들은 척한다
        for row in one {
            // 글자가 눌리지 않으면 그것을 담은 줄을 누른다
            if row.press() && wait(b, 2.0, done)?.is_some() {
                return Ok(());
            }
        }
    }
    stop("브라우저가 채워 줄 저장된 계정이 없어요.")
}

/// 한 화면에서 채울 칸과 누를 단추.
struct Form<N> {
    url: String,
    host: String,
    field: N,
    others: Vec<N>,
    button: (N, String),
    /// 암호를 내는 화면인가
    secret: usize,
}

/// 누를 것이 없으면 None.
fn form<N: Node>(got: Sight<N>, site: &str) -> Result<(String, Option<Form<N>>), Why> {
    let host = allowed(&got.url, site)?;
    if got.money {
        return stop("은행과 결제 화면에는 로그인하지 않아요.");
    }
    let path = Url::parse(&got.url).map(|u| u.path().to_string()).unwrap_or_default();
    if got.secret.len() > 1 || got.signup || SIGNUP_URL.is_match(&path) {
        return stop("가입하거나 암호를 바꾸는 화면이라 누르지 않았어요.");
    }
    let field = got.secret.first().or(got.text.first().filter(|_| got.text.len() == 1));
    let Some((node, web)) = field.filter(|_| !got.buttons.is_empty()) else { return Ok((host, None)) };
    let place = host_of(web);
    if base(&place) != base(&host) || money(&place) {
        return stop(format!("로그인 칸이 다른 곳({place})의 것이라 누르지 않았어요."));
    }
    let find = |rx: &regex::Regex| got.buttons.iter().find(|(_, at, said)| at == web && rx.is_match(said));
    let Some((button, _, said)) = find(&LOGIN).or_else(|| find(&NEXT)) else { return again("이 화면에서 로그인 단추를 찾지 못했어요.") };
    let others = if got.secret.is_empty() { vec![] } else { got.text.iter().filter(|(_, at)| at == web).take(1).map(|(n, _)| n.clone()).collect() };
    let form = Form { field: node.clone(), others, button: (button.clone(), said.clone()), secret: got.secret.len(), url: got.url.clone(), host: host.clone() };
    Ok((host, Some(form)))
}

/// 아이디 → 다음 → 암호 로 나뉜 화면까지. count 는 처음 누르기 바로 앞에 부른다.
pub(super) fn login<B: Browser>(b: &B, site: &str, count: impl Fn()) -> Result<Done, Why> {
    let mut steps: Vec<String> = vec![];
    for _ in 0..3 {
        let f = match form(look(&b.front()?), site)? {
            (_, Some(f)) => f,
            (host, None) if !steps.is_empty() => return Ok(Done { host, steps, left: false }),
            _ => return again("이 화면에서 로그인 칸과 단추를 찾지 못했어요."),
        };
        fill(b, &f.field, &f.others)?;
        // 채우는 사이 다른 창이 앞에 왔거나 다른 곳으로 갔으면 누르지 않는다
        let now = look(&b.front()?);
        if now.url != f.url || !now.buttons.iter().any(|x| x.0.same(&f.button.0)) {
            return again("화면이 바뀌었어요. 다시 확인해 주세요.");
        }
        if steps.is_empty() {
            count();
        }
        if !f.button.0.press() {
            return again("로그인 단추를 누르지 못했어요.");
        }
        steps.push(f.button.1);
        let moved = || Ok(Some(look(&b.front()?)).filter(|x| !x.url.is_empty() && (x.url != f.url || x.secret.len() != f.secret)));
        let Some(x) = wait(b, 8.0, moved)? else { return Ok(Done { host: f.host, steps, left: true }) };
        let more = !x.secret.is_empty() || x.text.len() == 1 && !x.buttons.is_empty();
        // 암호까지 냈는데 또 묻는다: 틀렸거나 인증 번호다. 되풀이하지 않는다
        if !more || f.secret > 0 {
            return Ok(Done { host: f.host, steps, left: more });
        }
    }
    Ok(Done { host: site.into(), steps, left: true })
}
