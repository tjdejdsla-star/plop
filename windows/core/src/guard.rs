//! 이 PC 안에서 온 요청을 받아도 되는지 본다(server/server.py 의 guard, server/localpeer.py).
//!
//! - 다른 웹페이지가 plop 을 부르지 못하게 한다. 이름을 127.0.0.1 로 바꿔치는 수법(DNS)은 Host 에서 걸린다.
//! - 맡긴 일이 스스로 권한을 올리거나 제 허용 카드를 누르지 못하게, 일 안에서는 정해진 곳에만 쓸 수 있다.
//!
//! 연결한 프로그램에서 부모를 따라 올라가 plop 에 닿으면 plop 이 띄운 일이다. 부모가 먼저 끝나 줄이 끊긴 것은
//! 일마다 하나씩 두는 묶음(os::proc)에 들었는지로 안다. 사용자가 연 plop 터미널의 셸(Humans)이나 plop 창의
//! 화면(WebView2)에 먼저 닿으면 사람이 누른 것이다.
//!
//! 윈도우 예약이나 다른 앱을 시켜 보내는 길은 잡지 못한다. 그것은 명령을 가르는 쪽(permissions)이
//! plop 주소로 보내는 명령을 늘 묻는 것으로 막는다.
use crate::app::A;
use crate::http::{bad, Bad, Peer, Rq};
use crate::os::{self, Holder, Process};
use crate::{chrome, front, link};
use parking_lot::RwLock;
use std::collections::HashSet;
use std::net::SocketAddr;

/// 사람이 앞에 앉아 있는 프로그램 번호. 터미널을 맡은 조각이 셸을 띄울 때 넣고 닫을 때 뺀다.
/// `app.of::<guard::Humans>().add(pid)`
#[derive(Default)]
pub struct Humans(RwLock<HashSet<u32>>);

impl Humans {
    pub fn add(&self, pid: u32) {
        self.0.write().insert(pid);
    }
    pub fn remove(&self, pid: u32) {
        self.0.write().remove(&pid);
    }
    fn has(&self, pid: u32) -> bool {
        self.0.read().contains(&pid)
    }
}

/// 이만큼 올라가도 plop 이 나오지 않으면 plop 밖의 프로그램이다.
const DEPTH: usize = 40;

/// 요청이 문을 지나도 되는지. 폰은 이을 때 이미 확인했고, 부를 수 있는 주소는 link 가 가른다.
/// 주인이 제 도메인으로 연 브라우저(front)는 여기서 확인하고, 그 뒤로는 폰과 같이 다룬다.
pub fn enter(app: &A, rq: &mut Rq) -> Result<(), Bad> {
    let Peer::Local(peer) = rq.from else { return Ok(()) };
    let host = rq.header("host").unwrap_or("").to_lowercase();
    let name = host.rsplit_once(':').filter(|(_, p)| p.bytes().all(|b| b.is_ascii_digit())).map(|(h, _)| h).unwrap_or(&host);
    let owner = front::owner(rq, name)?;
    if !owner && !["127.0.0.1", "localhost", "[::1]"].contains(&name) {
        return bad(403, "허용되지 않은 주소로 들어왔어요.");
    }
    if from_elsewhere(rq, &host) && !chrome::from_extension(rq) {
        return bad(403, "다른 사이트에서 보낸 요청은 받지 않아요.");
    }
    if !looks(rq) {
        // 이 이름표를 붙이면 브라우저가 다른 사이트의 쓰기를 먼저 묻는다(그래서 여기까지 오지 못한다)
        let ctype = rq.header("content-type").unwrap_or("").split(';').next().unwrap_or("").trim().to_lowercase();
        // 빌린 키로 보내는 글의 꼴은 받는 곳이 정한다. 그 문은 일마다 준 표로 따로 지킨다
        if ctype != "application/json" && !rq.path.starts_with("/keybox/use/") {
            return bad(415, "Content-Type 은 application/json 이어야 해요.");
        }
    }
    if owner {
        rq.from = Peer::Phone(front::WHO.into());
        return link::closed(rq).map_or(Ok(()), |(code, why)| bad(code, why));
    }
    if rq.path.starts_with("/internal/") && !peer.ip().is_loopback() {
        return bad(403, pc!("내부 연결은 PC 안에서만 쓸 수 있어요."));
    }
    not_from_job(app, rq, peer)
}

fn looks(rq: &Rq) -> bool {
    matches!(rq.method.as_str(), "GET" | "HEAD")
}

// ---------------------------------------------------------------- 다른 웹페이지
/// plop 의 화면이 아닌 웹페이지가 보냈나. 브라우저가 붙이는 머리말로 안다(브라우저가 아니면 없다).
pub(crate) fn from_elsewhere(rq: &Rq, host: &str) -> bool {
    if let Some(origin) = rq.header("origin") {
        return origin.split_once("://").is_none_or(|(_, h)| h.to_lowercase() != host);
    }
    if matches!(rq.header("sec-fetch-site"), None | Some("same-origin" | "none")) {
        return false;
    }
    // 링크를 눌러 plop 을 여는 것과, 가둔 틀 안의 결과 글이 제 그림을 부르는 것은 남에게서 온 것처럼 적힌다
    // 처음 켠 PC 는 "/" 가 "/welcome/" 로 넘기므로 처음 안내도 함께 연다. 넘어간 뒤에도 남에게서 온 것으로 적힌다
    let opens = matches!(rq.path.as_str(), "/" | "/welcome") && rq.header("sec-fetch-dest") == Some("document");
    let picture = rq.path.starts_with("/done/") && rq.path.contains("/img/");
    !(opens || picture)
}

/// 다른 곳에서 브라우저 화면째 넘어온 열기면 보낼 첫 화면. 부탁받은 것은 하지 않고 거절 글 대신 plop 을 보인다.
/// 첫 화면은 링크로도 열리는 곳이라 새로 열리는 것이 없다. 틀 안, 그림, 스크립트, 쓰기는 그대로 거절한다.
pub fn astray(rq: &Rq, guiding: impl FnOnce() -> bool) -> Option<&'static str> {
    let page = rq.method == "GET" && rq.header("sec-fetch-dest") == Some("document") && rq.header("origin").is_none();
    if !page || !matches!(rq.from, Peer::Local(_)) || matches!(rq.header("sec-fetch-site"), None | Some("same-origin" | "none")) {
        return None;
    }
    // 처음 안내를 마친 뒤에는 안내 화면도 되돌린다: 바깥 링크로 지우기 화면(#remove)이 뜨지 않게.
    // Origin 이 없으면 from_elsewhere 는 host 를 보지 않는다
    (rq.path == "/welcome" && !guiding() || from_elsewhere(rq, "")).then_some("/")
}

// ---------------------------------------------------------------- 맡긴 일
/// 맡긴 일이 바꾸기 요청을 보내도 되는 곳: 제 통로, AI 대리, 새 부탁, 새 판을 지은 명령이 알려 오는 곳(열쇠를 본다).
fn open_to_jobs(path: &str) -> bool {
    !for_people(path)
        && (path == "/capture"
            || path == "/workfolders"
            || path == "/own/built"
            || ["/internal/", "/plop/outside/", "/agent/", "/v1/", "/keybox/use/"].iter().any(|p| path.starts_with(p)))
}

/// 맡긴 일은 보지도 못하는 곳: 새 폰을 잇는 표(QR), 사람이 쓰는 터미널, Mac 화면, 통째 백업, 옛 자료 가져오기, 폰에 맡긴 문자와 메일, 키 보관소, 화면만 부르는 것.
/// 표를 보면 스스로 폰인 척 이어서 제 카드에 답할 수 있다. 터미널은 GET 으로 이어 글쇠를 보낸다.
pub(crate) fn for_people(path: &str) -> bool {
    let inside = ["/internal/link", "/internal/direct", "/internal/term", "/internal/moving", "/internal/macview", "/internal/macask", "/internal/keybox"];
    ["/macview", "/term", "/backup", "/phone"].iter().chain(&inside).any(|p| path.strip_prefix(p).is_some_and(|rest| rest.is_empty() || rest.starts_with('/')))
}

fn not_from_job(app: &A, rq: &Rq, peer: SocketAddr) -> Result<(), Bad> {
    if open_to_jobs(&rq.path) || looks(rq) && !for_people(&rq.path) {
        return Ok(());
    }
    match sender(app, peer, app.port()) {
        Sender::Person => Ok(()),
        Sender::Job => {
            bad(403, "plop 이 맡긴 일 안에서는 plop 설정·권한·키·터미널을 바꿀 수 없어요(쓸 수 있는 것: plop 도구, 새 부탁). plop 화면에서 해 주세요.")
        }
        // 일이 보내자마자 끊으면 누구인지 찾을 틈이 없다. 답을 기다리는 화면은 끊지 않는다
        Sender::Gone => bad(403, "누가 보냈는지 알 수 없는 요청은 받지 않아요."),
    }
}

/// 맡긴 일이 보낸 요청인가. 일에도 열어 둔 주소(새 부탁)가 권한을 덜 줄 때 쓴다. 누구인지 모르면 일로 본다.
pub fn sent_by_job(app: &A, rq: &Rq) -> bool {
    matches!(&rq.from, Peer::Local(peer) if from_job(app, *peer, app.port()))
}

/// 이 plop 이 연 문(port)으로 온 것을 맡긴 일이 보냈나. 누구인지 모르면 일로 본다.
pub fn from_job(app: &A, peer: SocketAddr, port: u16) -> bool {
    sender(app, peer, port) != Sender::Person
}

#[derive(PartialEq, Debug)]
enum Sender {
    Person,
    Job,
    /// 보내자마자 끊어 누구인지 알 수 없다
    Gone,
}

fn sender(app: &A, peer: SocketAddr, port: u16) -> Sender {
    match os::peer(peer.port(), port) {
        Holder::Gone => Sender::Gone,
        Holder::Unknown => Sender::Person, // 물어볼 수 없는 PC 에서 화면까지 멈추지 않게
        Holder::Program(pid) => {
            let all = os::processes();
            match all.iter().any(|p| p.pid == pid) {
                false => Sender::Gone,
                true if job_in(app, &all, pid) => Sender::Job,
                true => Sender::Person,
            }
        }
    }
}

/// 이 프로그램이 plop 이 맡긴 일인가. HTTP 가 아닌 길(윈도우 알림의 단추)로 온 답도 이것으로 가린다.
pub fn is_job(app: &A, pid: u32) -> bool {
    job_in(app, &os::processes(), pid)
}

fn job_in(app: &A, all: &[Process], pid: u32) -> bool {
    let (plop, humans) = (std::process::id(), app.of::<Humans>());
    let up = |pid| parent(all, pid, os::started);
    match above(pid, plop, |p| humans.has(p) || is_window(all, p, plop), up) {
        Above::Plop => true,
        Above::Person => false,
        // 사람의 터미널에서 띄워 두고 껍데기가 먼저 끝난 것은 일이 아니다
        Above::Nobody => pid != plop && os::proc::ours(pid) && crate::term::owner(app, pid).is_none(),
    }
}

/// 부모 프로그램. 윈도우는 부모가 꺼지면 그 번호를 다른 프로그램이 물려받으므로, 나중에 켜진 것은 부모가 아니다.
fn parent(all: &[Process], pid: u32, started: impl Fn(u32) -> Option<u64>) -> Option<u32> {
    let up = all.iter().find(|p| p.pid == pid)?.parent;
    match (started(up), started(pid)) {
        (Some(a), Some(b)) if a > b => None,
        _ => Some(up),
    }
}

/// plop 창의 화면. 맡긴 일은 plop 바로 아래에 이 이름으로 뜰 수 없다.
fn is_window(all: &[Process], pid: u32, plop: u32) -> bool {
    all.iter().any(|p| p.pid == pid && p.parent == plop && p.name.eq_ignore_ascii_case("msedgewebview2.exe"))
}

/// 부모를 따라 올라가 처음 만난 것.
#[derive(PartialEq, Debug)]
enum Above {
    /// plop: 맡긴 일이다
    Plop,
    /// 사람이 앞에 앉은 것
    Person,
    /// 어느 쪽도 아니다(plop 자신, 다른 프로그램, 중간의 부모가 끝나 줄이 끊긴 것)
    Nobody,
}

fn above(pid: u32, plop: u32, human: impl Fn(u32) -> bool, parent: impl Fn(u32) -> Option<u32>) -> Above {
    let mut at = pid;
    for _ in 0..DEPTH {
        if at == plop {
            break;
        }
        if human(at) {
            return Above::Person;
        }
        match parent(at) {
            Some(up) if up == plop => return Above::Plop,
            Some(up) if up > 1 && up != at => at = up,
            _ => break,
        }
    }
    Above::Nobody
}

#[cfg(test)]
mod tests {
    use super::*;

    /// 1 ← 10(plop) ← 20(claude) ← 30(node) ← 40(curl), 10 ← 50(터미널 셸) ← 60(curl), 1 ← 70(다른 프로그램)
    fn up(pid: u32) -> Option<u32> {
        [(10, 1), (20, 10), (30, 20), (40, 30), (50, 10), (60, 50), (70, 1)].iter().find(|p| p.0 == pid).map(|p| p.1)
    }

    #[test]
    fn a_grandchild_of_plop_is_a_job() {
        let who = |pid| above(pid, 10, |p| p == 50, up);
        assert_eq!((who(20), who(40)), (Above::Plop, Above::Plop));
        assert_eq!(who(60), Above::Person, "사용자가 연 터미널은 사람이다");
        assert_eq!((who(10), who(70), who(99)), (Above::Nobody, Above::Nobody, Above::Nobody));
    }

    #[test]
    fn the_window_of_plop_is_a_person() {
        let one = |pid, parent, name: &str| Process { pid, parent, name: name.into() };
        let all = [
            one(10, 1, "plop.exe"),
            one(20, 10, "msedgewebview2.exe"),
            one(21, 20, "msedgewebview2.exe"),
            one(30, 10, "claude.exe"),
            one(31, 30, "msedgewebview2.exe"),
        ];
        let who = |pid| above(pid, 10, |p| is_window(&all, p, 10), |p| parent(&all, p, |_| None));
        assert_eq!((who(20), who(21)), (Above::Person, Above::Person));
        assert_eq!(who(31), Above::Plop, "일이 띄운 것은 이름이 같아도 일이다");
    }

    #[test]
    fn a_reused_number_is_not_a_parent() {
        let all = [Process { pid: 10, parent: 1, name: "plop.exe".into() }, Process { pid: 20, parent: 10, name: "chrome.exe".into() }];
        // chrome 의 부모 번호를 나중에 켜진 plop 이 물려받았다
        let started = |pid| Some(if pid == 10 { 500 } else { 100 });
        assert_eq!(parent(&all, 20, started), None);
        assert_eq!(above(20, 10, |_| false, |p| parent(&all, p, started)), Above::Nobody);
    }

    #[test]
    fn a_loop_of_parents_ends() {
        assert_eq!(above(5, 10, |_| false, |p| Some(if p == 5 { 6 } else { 5 })), Above::Nobody);
    }

    #[test]
    fn jobs_may_use_only_their_own_doors() {
        assert!(open_to_jobs("/internal/asks") && open_to_jobs("/capture"));
        assert!(!open_to_jobs("/ask/3") && !open_to_jobs("/permissions") && !open_to_jobs("/capture/undo"));
        assert!(!open_to_jobs("/internal/link/pair") && !open_to_jobs("/internal/direct/state") && open_to_jobs("/internal/linkage"));
    }

    /// 새 주소를 더해도 일에게 저절로 열리지 않는다. 여기에 걸리면 정말 일이 불러도 되는지 먼저 생각한다.
    #[test]
    fn every_address_that_changes_something_is_shut_to_jobs() {
        let open: Vec<String> = crate::pieces::router().list().into_iter().filter(|(m, p)| *m != "GET" && open_to_jobs(p)).map(|(_, p)| p).collect();
        let odd: Vec<&String> =
            open.iter().filter(|p| !["/internal/", "/plop/outside/", "/agent/", "/v1/", "/keybox/use/"].iter().any(|w| p.starts_with(w))).collect();
        assert!(odd.iter().all(|p| ["/capture", "/workfolders", "/own/built"].contains(&p.as_str())), "{odd:?}");
        assert!(open.iter().all(|p| !p.contains("/link") && !p.contains("/pair")), "{open:?}");
    }

    fn asks(method: &str, path: &str, heads: &[(&'static str, &'static str)]) -> Rq {
        let mut h = axum::http::HeaderMap::new();
        for (k, v) in heads {
            h.insert(*k, axum::http::HeaderValue::from_static(v));
        }
        Rq::new(method, path, h, Default::default(), Peer::Local(([127, 0, 0, 1], 50000).into()))
    }

    #[test]
    fn another_web_page_reaches_nothing() {
        const HOST: &str = "127.0.0.1:8787";
        let far = |path: &str, heads: &[(&'static str, &'static str)]| from_elsewhere(&asks("GET", path, heads), HOST);
        assert!(far("/state", &[("origin", "http://evil.example")]) && far("/state", &[("origin", "null")]));
        assert!(far("/term/1/ws", &[("origin", "http://127.0.0.1:3000")]), "같은 PC 의 다른 서버도 남이다");
        for site in ["cross-site", "same-site"] {
            assert!(far("/i18n.js", &[("sec-fetch-site", site), ("sec-fetch-dest", "script")]));
            assert!(far("/", &[("sec-fetch-site", site), ("sec-fetch-dest", "iframe")]), "남의 틀 안에는 뜨지 않는다");
            assert!(far("/att/x/y.png", &[("sec-fetch-site", site), ("sec-fetch-dest", "image")]));
        }
    }

    #[test]
    fn the_screen_of_plop_and_plain_programs_get_in() {
        const HOST: &str = "127.0.0.1:8787";
        let far = |path: &str, heads: &[(&'static str, &'static str)]| from_elsewhere(&asks("GET", path, heads), HOST);
        assert!(!far("/state", &[]), "브라우저가 아닌 것");
        assert!(!far("/capture", &[("origin", "http://127.0.0.1:8787"), ("sec-fetch-site", "same-origin")]));
        assert!(!far("/", &[("sec-fetch-site", "none"), ("sec-fetch-dest", "document")]));
        assert!(!far("/", &[("sec-fetch-site", "cross-site"), ("sec-fetch-dest", "document")]), "링크를 눌러 여는 것");
        assert!(!far("/welcome/", &[("sec-fetch-site", "cross-site"), ("sec-fetch-dest", "document")]), "처음 안내");
        assert!(far("/welcome/", &[("sec-fetch-site", "cross-site"), ("sec-fetch-dest", "iframe")]));
        assert!(!far("/done/3/doc/img/0", &[("sec-fetch-site", "cross-site"), ("sec-fetch-dest", "image")]), "가둔 틀 안의 결과 글이 부르는 그림");
    }

    #[test]
    fn a_page_opened_from_elsewhere_lands_on_the_first_screen() {
        for site in ["cross-site", "same-site"] {
            let page = [("sec-fetch-site", site), ("sec-fetch-dest", "document")];
            for path in ["/welcome/welcome.js", "/internal/direct", "/state"] {
                assert_eq!(astray(&asks("GET", path, &page), || true), Some("/"), "{path}: 거절 글을 화면으로 내지 않는다");
            }
            // 처음 켠 PC 에서 "/" 는 "/welcome/" 로 넘긴다. 둘 다 되돌리지 않아야 돌고 돌지 않는다
            for path in ["/", "/welcome/"] {
                assert_eq!(astray(&asks("GET", path, &page), || true), None, "{path}: 그대로 연다");
            }
            assert_eq!(astray(&asks("GET", "/welcome/", &page), || false), Some("/"), "안내를 마쳤으면 첫 화면으로");
            assert_eq!(astray(&asks("GET", "/", &page), || false), None);
            assert_eq!(astray(&asks("POST", "/engines/connect", &page), || true), None, "다른 사이트의 쓰기는 거절한다");
            assert_eq!(astray(&asks("GET", "/state", &[("sec-fetch-site", site), ("sec-fetch-dest", "iframe")]), || true), None);
            assert_eq!(astray(&asks("GET", "/state", &[("sec-fetch-site", site), ("sec-fetch-dest", "empty")]), || true), None);
        }
        let own = [("sec-fetch-site", "same-origin"), ("sec-fetch-dest", "document")];
        assert_eq!(astray(&asks("GET", "/state", &own), || false), None, "plop 안에서 가는 것은 그 화면 그대로");
    }
}
