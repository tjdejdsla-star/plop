use super::*;
use crate::store::NewJob;
use crate::testing::{without_english, Plop};
use std::cell::{Cell, RefCell};
use std::rc::Rc;

#[derive(Default)]
struct Spot {
    role: &'static str,
    sub: &'static str,
    name: String,
    url: String,
    n: Cell<usize>,
    kids: RefCell<Vec<Fake>>,
    /// 누르면 비울 칸과 채울 칸
    empties: RefCell<Option<Fake>>,
    fills: RefCell<Vec<Fake>>,
    pressed: Rc<RefCell<Vec<String>>>,
}

#[derive(Clone)]
struct Fake(Rc<Spot>);

impl Node for Fake {
    fn kids(&self) -> Vec<Fake> {
        self.0.kids.borrow().clone()
    }

    fn tag(&self, what: &str) -> String {
        match what {
            "AXRole" => self.0.role.into(),
            "AXSubrole" => self.0.sub.into(),
            "AXTitle" => self.0.name.clone(),
            _ => String::new(),
        }
    }

    fn url(&self) -> String {
        self.0.url.clone()
    }

    fn filled(&self) -> usize {
        self.0.n.get()
    }

    fn same(&self, other: &Fake) -> bool {
        Rc::ptr_eq(&self.0, &other.0)
    }

    fn press(&self) -> bool {
        self.0.pressed.borrow_mut().push(self.0.name.clone());
        self.0.fills.borrow().iter().for_each(|f| f.0.n.set(9));
        if let Some(web) = self.0.empties.borrow().as_ref() {
            web.0.kids.borrow_mut().clear();
        }
        true
    }

    fn focus(&self) {}
}

/// 지어낸 로그인 화면.
struct Page {
    url: &'static str,
    title: &'static str,
    /// 암호 칸 수
    secret: usize,
    /// 브라우저가 내민 계정 수
    popup: usize,
    button: &'static str,
    /// 칸이 든 안쪽 화면의 주소
    frame: &'static str,
    filled: bool,
    /// 단추를 누르면 확인 창이 뜬다
    asks: bool,
}

const LOGIN: Page =
    Page { url: "https://login.example.com/in", title: "책방 로그인", secret: 1, popup: 0, button: "로그인", frame: "", filled: false, asks: false };
const FILLED: Page = Page { filled: true, ..LOGIN };

struct Desk {
    app: Fake,
    window: Fake,
    pressed: Rc<RefCell<Vec<String>>>,
    asks: bool,
}

impl Browser for Rc<Desk> {
    type At = Fake;

    fn front(&self) -> Result<Fake, Why> {
        if self.asks && self.pressed.borrow().iter().any(|p| p == "로그인") {
            return stop("확인 창");
        }
        Ok(self.window.clone())
    }

    fn whole(&self) -> Fake {
        self.app.clone()
    }

    fn down(&self) {}

    fn rest(&self, _: Duration) {}
}

impl Page {
    fn desk(&self) -> Rc<Desk> {
        let pressed = Rc::new(RefCell::new(vec![]));
        let spot = |role, name: &str, kids: Vec<Fake>| Spot { role, name: name.into(), kids: kids.into(), pressed: pressed.clone(), ..Spot::default() };
        let one = |s: Spot| Fake(Rc::new(s));
        let secret: Vec<Fake> = (0..self.secret)
            .map(|_| one(Spot { sub: "AXSecureTextField", n: Cell::new(if self.filled { 9 } else { 0 }), ..spot("AXTextField", "암호", vec![]) }))
            .collect();
        let go = one(spot("AXButton", self.button, vec![]));
        let body = [one(spot("AXTextField", "아이디", vec![]))]
            .into_iter()
            .chain(secret.clone())
            .chain([one(spot("AXButton", "Google로 로그인", vec![])), go.clone()]);
        let body: Vec<Fake> = body.collect();
        let body = if self.frame.is_empty() { body } else { vec![one(Spot { url: self.frame.into(), ..spot("AXWebArea", "", body) })] };
        let web = one(Spot { url: self.url.into(), ..spot("AXWebArea", self.title, body) });
        *go.0.empties.borrow_mut() = Some(web.clone());
        let window = one(Spot { sub: "AXStandardWindow", ..spot("AXWindow", "창", vec![web]) });
        let row = |i| one(Spot { fills: secret.clone().into(), ..spot("AXMenuItem", &format!("계정{i}"), vec![]) });
        let rows: Vec<Fake> = (0..self.popup).map(row).chain([one(spot("AXMenuItem", "비밀번호 관리...", vec![]))]).collect();
        let popup = (self.popup > 0).then(|| one(Spot { sub: "AXUnknown", ..spot("AXWindow", "", vec![one(spot("AXMenu", "", rows))]) }));
        let app = one(spot("AXApplication", "브라우저", [window.clone()].into_iter().chain(popup).collect()));
        Rc::new(Desk { app, window, pressed, asks: self.asks })
    }
}

pub fn plop(name: &str) -> Plop {
    crate::temp::data(name);
    let p = Plop::new();
    conf::save(json!({"perm_level": "super"})).unwrap();
    p
}

pub fn job(p: &Plop) -> Row {
    let id = p.store().add_job(NewJob { title: "책방 주문 보기".into(), raw: "책방 주문 보기".into(), ..NewJob::default() });
    p.store().job(id).unwrap()
}

/// → (답, 누른 것)
fn go(p: &Plop, j: &Row, page: &Page, site: &str) -> (Result<Value, (u16, String)>, Vec<String>) {
    let (desk, d) = (page.desk(), json!({"app": "safari", "site": site}));
    let got = run(&Turn { app: &p.app, job: j, d: &d }, |_| Ok(desk.clone()));
    let pressed = desk.pressed.borrow().clone();
    (got.map_err(|b| (b.code, b.msg)), pressed)
}

#[test]
fn the_one_saved_account_is_filled_and_the_button_pressed() {
    let p = plop("signin-fill");
    let j = job(&p);
    let (got, pressed) = go(&p, &j, &Page { popup: 1, ..LOGIN }, "example.com");
    let got = got.unwrap();
    assert!(got["ok"] == true && got["pressed"] == json!(["로그인"]) && pressed.ends_with(&["계정0".into(), "로그인".into()]), "{got} {pressed:?}");
    let log = p.store().q("SELECT title, what, note, status, cat FROM asks WHERE job_id=?", [j.i("id")]);
    assert_eq!((log.len(), log[0].s("title"), log[0].s("status"), log[0].s("cat")), (1, "login.example.com 에 로그인", "allowed", "press"));
    assert!(log[0].s("what").contains("1번째") && !format!("{got}{}", log[0].s("what")).contains("계정0"), "계정 이름은 어디에도 남지 않는다");
    let said = [log[0].s("title").to_string(), log[0].s("what").to_string(), log[0].s("note").to_string()];
    let after = p.store().job(j.i("id")).unwrap();
    let notes = after.v("notes");
    let notes = notes.as_array().unwrap().iter().map(|n| st(&n["t"]).to_string());
    assert_eq!(without_english(said.into_iter().chain(notes)), Vec::<String>::new());
    assert_eq!(go(&p, &job(&p), &FILLED, "example.com").1, ["로그인"], "이미 찼으면 단추만 누른다");
    assert_eq!(go(&p, &job(&p), &Page { frame: "https://idmsa.example.com/x", popup: 1, ..LOGIN }, "example.com").0.unwrap()["ok"], true);
}

#[test]
fn what_a_person_should_do_is_left_and_written_down() {
    let p = plop("signin-left");
    for (name, page, site) in [
        ("은행 주소", Page { url: "https://www.mybank.com/login", ..FILLED }, "mybank.com"),
        ("이름에 은행이 없는 은행", Page { url: "https://secure.chase.com/in", ..FILLED }, "chase.com"),
        ("결제 주소", Page { url: "https://pay.example.com/login", ..FILLED }, "example.com"),
        ("결제 제목", Page { title: "카드사 결제", ..FILLED }, "example.com"),
        ("암호 칸이 둘", Page { secret: 2, ..FILLED }, "example.com"),
        ("암호 칸이 하나인 가입 화면", Page { title: "계정 만들기", button: "계속", ..FILLED }, "example.com"),
        ("주소로 알아보는 암호 바꾸기", Page { url: "https://login.example.com/reset-password", button: "계속", ..FILLED }, "example.com"),
        ("https 가 아님", Page { url: "http://login.example.com/", ..FILLED }, "example.com"),
        ("다른 곳의 안쪽 화면", Page { frame: "https://evil.test/x", ..FILLED }, "example.com"),
        ("계정이 여럿", Page { popup: 2, ..LOGIN }, "example.com"),
        ("저장된 계정 없음", LOGIN, "example.com"),
    ] {
        let j = job(&p);
        p.store().update_job(j.i("id"), json!({"status": "running"}));
        let j = p.store().job(j.i("id")).unwrap();
        let (got, pressed) = go(&p, &j, &page, site);
        assert_eq!(got.as_ref().map_err(|e| e.0), Err(403), "{name}: {got:?}");
        assert!(!pressed.iter().any(|b| ["로그인", "계속"].contains(&b.as_str())), "{name}: {pressed:?}");
        let own = p.store().get(&format!("lastask:{}", j.i("id")))["self"].clone();
        assert!(own.as_array().is_some_and(|o| o.len() == 1) && !own.to_string().contains("계정0"), "{name}: {own}");
        assert_eq!(p.store().n("SELECT COUNT(*) FROM asks WHERE job_id=?", [j.i("id")]), 0, "{name}: 묻느라 멈추지 않는다");
    }
}

#[test]
fn another_address_or_button_is_not_pressed() {
    let p = plop("signin-other");
    let j = job(&p);
    for (page, site) in [
        (Page { url: "https://example.com.evil.test/", ..FILLED }, "example.com"),
        (Page { url: "https://a.co.kr/in", ..FILLED }, "co.kr"),
        (Page { button: "동의하고 가입", ..FILLED }, "example.com"),
        (FILLED, "https://example.com/"),
        (FILLED, "example"),
    ] {
        let (got, pressed) = go(&p, &j, &page, site);
        assert_eq!((got.map_err(|e| e.0), pressed.len()), (Err(400), 0), "{site}");
    }
    let mail = json!({"app": "mail", "site": "example.com"});
    assert_eq!(run(&Turn { app: &p.app, job: &j, d: &mail }, |_| Ok(FILLED.desk())).unwrap_err().code, 400);
    conf::save(json!({"perm_level": "auto"})).unwrap();
    assert_eq!(go(&p, &j, &FILLED, "example.com").0.unwrap_err().0, 403, "Super 가 아니면 하지 않는다");
}

#[test]
fn a_site_is_tried_three_times_at_most() {
    let p = plop("signin-times");
    let (j, asks) = (job(&p), Page { asks: true, ..FILLED });
    for _ in 0..3 {
        assert_eq!(go(&p, &j, &asks, "example.com").0.unwrap_err().0, 403);
    }
    assert_eq!(go(&p, &j, &FILLED, "example.com").1.len(), 0, "누른 뒤 멈춘 것도 센다");
    let j = job(&p);
    for _ in 0..3 {
        go(&p, &j, &FILLED, "example.com").0.unwrap();
    }
    assert!(go(&p, &j, &FILLED, "login.example.com").0.unwrap_err().1.contains("횟수를 다 썼어요"), "앞 이름을 바꿔도 같은 사이트다");
    assert_eq!(["a.github.io", "a.b.co.kr", "login.example.com"].map(base), ["a.github.io", "b.co.kr", "example.com"]);
}
