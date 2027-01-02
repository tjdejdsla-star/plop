//! 저장된 계정으로 로그인(server/sitelogin.py). Super 일이, 브라우저가 이미 저장해 둔 계정을 채우게 하고 로그인 단추를 누른다.
//!
//! 하지 않는 것: 암호를 읽거나 쳐 넣기(찼는지는 글자 수로만 안다), Mac 의 암호 창 누르기, 가입과 암호 바꾸기 화면, 은행과 결제 사이트.
//! 계정 이름은 돌려주지도 적지도 않는다.
mod flow;
#[cfg(all(test, target_os = "macos"))]
mod real;
#[cfg(test)]
mod tests;
use super::tools::Turn;
use crate::lastask;
use crate::permissions::chrome::money;
use crate::prelude::*;
use crate::threads::text::rx;
use parking_lot::Mutex;
use std::time::Duration;
use url::Url;

/// 틀린 암호로 계정이 잠기지 않게, 한 일에서 한 사이트에 누르는 횟수와 사이트 수
const PER_SITE: i64 = 3;
const SITES: usize = 3;
const REST: &str = "나머지를 끝까지 하세요. 이 로그인은 사용자가 직접 할 것으로 적어 두었어요.";

rx!(SITE, r"^[a-z0-9](?:[a-z0-9.-]{0,250}[a-z0-9])?$");

/// 접근성 나무의 한 칸.
pub trait Node: Clone {
    fn kids(&self) -> Vec<Self>;
    /// 짧은 이름표(AXRole, AXTitle). 없으면 빈 글.
    fn tag(&self, what: &str) -> String;
    fn url(&self) -> String;
    /// 칸에 든 글자 수. 글자는 꺼내지 않는다.
    fn filled(&self) -> usize;
    fn same(&self, other: &Self) -> bool;
    fn press(&self) -> bool;
    fn focus(&self);
}

/// 브라우저 하나.
pub trait Browser {
    type At: Node;
    /// 지금 앞에 있는 창. 확인 창이 떠 있으면 Err 로 멈춘다.
    fn front(&self) -> Result<Self::At, Why>;
    /// 창 밖에 뜬 목록까지 담은 프로그램 전체
    fn whole(&self) -> Self::At;
    /// 커서가 있는 칸에서 아래 화살표: 저장된 계정 목록을 편다.
    fn down(&self);
    fn rest(&self, long: Duration);
}

/// 누르지 않은 까닭.
#[derive(Debug, PartialEq)]
pub enum Why {
    /// 여기부터는 사람이 한다
    Stop(String),
    /// 화면을 고쳐 다시 부르면 된다
    Again(String),
}

fn stop<T>(say: impl Into<String>) -> Result<T, Why> {
    Err(Why::Stop(say.into()))
}

fn again<T>(say: impl Into<String>) -> Result<T, Why> {
    Err(Why::Again(say.into()))
}

/// 같은 곳인지 볼 이름: a.b.example.co.kr → example.co.kr
fn base(host: &str) -> String {
    // 나라 이름 앞에 한 칸 더 붙는 것
    const SECOND: [&str; 16] = ["co", "com", "net", "org", "or", "go", "gov", "ac", "edu", "ne", "re", "pe", "mil", "hs", "ms", "es"];
    // 앞 이름마다 주인이 다른 곳
    const SHARED: [&str; 13] = [
        "github.io",
        "gitlab.io",
        "vercel.app",
        "netlify.app",
        "pages.dev",
        "workers.dev",
        "web.app",
        "firebaseapp.com",
        "herokuapp.com",
        "azurewebsites.net",
        "cloudfront.net",
        "blogspot.com",
        "tistory.com",
    ];
    let host = host.to_lowercase();
    let p: Vec<&str> = host.split('.').collect();
    let last = |n: usize| p[p.len().saturating_sub(n)..].join(".");
    if SHARED.contains(&last(2).as_str()) {
        return host;
    }
    let deep = p.len() > 2 && p[p.len() - 1].len() == 2 && (SECOND.contains(&p[p.len() - 2]) || p[p.len() - 2].len() <= 3);
    last(if deep { 3 } else { 2 })
}

fn host_of(url: &str) -> String {
    Url::parse(url).ok().and_then(|u| u.host_str().map(|h| h.trim_matches(['[', ']']).to_lowercase())).unwrap_or_default()
}

/// 창의 주소가 부탁한 사이트인가 → 그 이름.
fn allowed(url: &str, site: &str) -> Result<String, Why> {
    let host = host_of(url);
    let near = ["127.0.0.1", "localhost", "::1"].contains(&host.as_str());
    if host.is_empty() || !(url.starts_with("https:") || near && url.starts_with("http:")) {
        return stop("안전한 주소(https)가 아니라서 로그인하지 않았어요.");
    }
    // site 를 co.kr 처럼 넓게 적은 것도 거른다
    if host != site && !host.ends_with(&format!(".{site}")) || base(&host) != base(site) {
        return again(format!("앞에 있는 창은 {host} 예요. {site} 로그인 화면을 먼저 열어 주세요."));
    }
    if money(&host) {
        return stop("은행과 결제 사이트에는 로그인하지 않아요.");
    }
    Ok(host)
}

/// 일이 부른다: {app: safari|chrome, site}. open 은 그 브라우저를 잡는다.
pub(super) fn run<B: Browser>(t: &Turn<'_>, open: impl FnOnce(&str) -> Result<B, Why>) -> Result<Value, Bad> {
    static ONE: Mutex<()> = Mutex::new(());
    let (s, id) = (&t.app.store, t.job.i("id"));
    let (app, site) = (st(&t.d["app"]), st(&t.d["site"]).trim().trim_end_matches('.').to_lowercase());
    if !["safari", "chrome"].contains(&app) {
        return bad(400, "Safari 나 Chrome 에서만 할 수 있어요.");
    }
    if !SITE.is_match(&site) || !site.contains('.') && site != "localhost" {
        return bad(400, "site 는 developer.apple.com 처럼 사이트 이름만 적어 주세요.");
    }
    if !lastask::on(s, t.job) {
        return bad(403, "Super 로 맡긴 일에서만 할 수 있어요.");
    }
    let hand = |why: &str| lastask::by_hand(s, t.job, &format!("{site} 에 로그인하기{why}"));
    if money(&site) {
        hand("");
        return bad(403, format!("은행과 결제 사이트에는 로그인하지 않아요. {REST}"));
    }
    let _one = ONE.lock();
    let place = base(&site); // 앞 이름만 바꿔 횟수를 넘기지 못하게
    let seen = t.trail("signin");
    let times = int(&seen[&place]);
    if times >= PER_SITE || times == 0 && seen.as_object().is_some_and(|m| m.len() >= SITES) {
        hand("");
        return bad(403, format!("이 일에서 누를 수 있는 횟수를 다 썼어요. 다시 누르지 말고 {REST}"));
    }
    // 누른 뒤에 무엇이 떠서 멈추더라도 센 것은 남는다
    let count = || t.mark(id, |all| all["signin"][&place] = json!(times + 1));
    match open(app).and_then(|b| flow::login(&b, &site, count)) {
        Ok(done) => {
            log(t, &done.host, times + 1);
            let say = match done.left {
                true => {
                    "눌렀지만 아직 로그인 화면이에요. 인증 번호나 Mac 암호가 필요하면 직접 넣지 말고, 결과의 '내가 할 일:' 에 적은 뒤 나머지를 끝까지 하세요."
                }
                false => "로그인 단추를 눌렀어요. 화면을 다시 확인하세요.",
            };
            Ok(json!({"ok": !done.left, "site": done.host, "pressed": done.steps, "say": say}))
        }
        Err(Why::Again(say)) => bad(400, say),
        Err(Why::Stop(say)) => {
            hand(&format!(" ({say})"));
            bad(403, format!("{say} 다른 길로 로그인하지 말고 {REST}"))
        }
    }
}

/// 권한 기록 한 줄: 사이트 이름과 횟수만.
fn log(t: &Turn<'_>, host: &str, times: i64) {
    let (s, id, at) = (&t.app.store, t.job.i("id"), now());
    s.x(
        "INSERT INTO asks(job_id,kind,title,what,frm,mac,status,note,blocking,created,decided,cat) VALUES(?,?,?,?,?,0,'allowed',?,0,?,?,'press')",
        rusqlite::params![
            id,
            "Mac에서 직접",
            format!("{host} 에 로그인"),
            format!("저장된 계정을 채우고 로그인 단추를 눌렀어요 · {times}번째"),
            head(t.job.s("title"), 80),
            "Super: 저장된 계정으로 로그인",
            at,
            at
        ],
    );
    s.note_quiet(id, &format!("{host} 에 저장된 계정으로 로그인했어요 ({times}번째)"));
}
