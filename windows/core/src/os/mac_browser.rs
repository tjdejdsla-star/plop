//! 접근성(AX)으로 보는 브라우저의 앞 창. 이름표와 주소만 읽고, 칸에 든 글자는 몇 자인지만 안다.
use super::imp;
use super::mac_allow::{function, APPS};
use super::mac_cf::{self as cf, kCFBooleanTrue, Own, Raw};
use crate::agents::signin::{Browser, Node, Why};
use crate::util::{head, one_line};
use std::ffi::{c_int, c_void};
use std::path::{Path, PathBuf};
use std::rc::Rc;
use std::sync::LazyLock;
use std::time::Duration;

type Get = unsafe extern "C" fn(Raw, Raw, *mut Raw) -> c_int;
type Set = unsafe extern "C" fn(Raw, Raw, Raw) -> c_int;
type Do = unsafe extern "C" fn(Raw, Raw) -> c_int;
type Of = unsafe extern "C" fn(c_int) -> Raw;
type Wait = unsafe extern "C" fn(Raw, f32) -> c_int;
type Kind = unsafe extern "C" fn() -> usize;
type Key = unsafe extern "C" fn(Raw, u16, bool) -> Raw;
type Post = unsafe extern "C" fn(c_int, Raw);

struct Ax {
    get: Get,
    set: Set,
    act: Do,
    of: Of,
    wait: Wait,
    kind: Kind,
    key: Key,
    post: Post,
}

/// 로그인을 부탁받을 때만 연다.
static AX: LazyLock<Option<Ax>> = LazyLock::new(|| {
    // SAFETY: ApplicationServices 의 공개된 함수를 제 모양대로 받는다
    unsafe {
        type Any = *mut c_void;
        Some(Ax {
            get: std::mem::transmute::<Any, Get>(function(APPS, c"AXUIElementCopyAttributeValue")?),
            set: std::mem::transmute::<Any, Set>(function(APPS, c"AXUIElementSetAttributeValue")?),
            act: std::mem::transmute::<Any, Do>(function(APPS, c"AXUIElementPerformAction")?),
            of: std::mem::transmute::<Any, Of>(function(APPS, c"AXUIElementCreateApplication")?),
            wait: std::mem::transmute::<Any, Wait>(function(APPS, c"AXUIElementSetMessagingTimeout")?),
            kind: std::mem::transmute::<Any, Kind>(function(APPS, c"AXUIElementGetTypeID")?),
            key: std::mem::transmute::<Any, Key>(function(APPS, c"CGEventCreateKeyboardEvent")?),
            post: std::mem::transmute::<Any, Post>(function(APPS, c"CGEventPostToPid")?),
        })
    }
});

/// 화면의 한 칸.
#[derive(Clone)]
pub struct At(Rc<Own>, &'static Ax);

impl At {
    fn new(v: Raw, ax: &'static Ax) -> Option<At> {
        // SAFETY: 값 없이 부르는 물음이다
        (cf::kind(v) == Some(unsafe { (ax.kind)() })).then(|| cf::kept(v).map(|o| At(Rc::new(o), ax)))?
    }

    fn get(&self, what: &str) -> Option<Own> {
        let (key, mut out) = (Own::text(what)?, std::ptr::null());
        // SAFETY: 살아 있는 칸과 이름, 받을 자리를 준다. 받은 것은 Own 이 놓는다
        let code = unsafe { (self.1.get)(self.0.raw(), key.raw(), &mut out) };
        Own::new(out).filter(|_| code == 0)
    }

    fn at(&self, what: &str) -> Option<At> {
        At::new(self.get(what)?.raw(), self.1)
    }

    /// 시험이 지어낸 계정을 적을 때만.
    #[cfg(test)]
    pub fn write(&self, text: &str) {
        let (key, text) = (Own::text("AXValue").unwrap(), Own::text(text).unwrap());
        // SAFETY: 살아 있는 칸과 두 글을 준다
        unsafe { (self.1.set)(self.0.raw(), key.raw(), text.raw()) };
    }

    fn list(&self, what: &str) -> Vec<At> {
        const MOST: usize = 400;
        let got = self.get(what).map(|l| cf::each(l.raw(), |k| At::new(k, self.1))).unwrap_or_default();
        got.into_iter().take(MOST).collect()
    }
}

impl Node for At {
    fn kids(&self) -> Vec<At> {
        self.list("AXChildren")
    }

    fn tag(&self, what: &str) -> String {
        self.get(what).and_then(|v| cf::text_of(v.raw())).map(|t| head(&one_line(&t), 128)).unwrap_or_default()
    }

    fn url(&self) -> String {
        self.get("AXURL").and_then(|v| cf::url_of(v.raw())).unwrap_or_default()
    }

    fn filled(&self) -> usize {
        self.get("AXValue").map_or(0, |v| cf::length(v.raw()))
    }

    fn same(&self, other: &At) -> bool {
        cf::same(self.0.raw(), other.0.raw())
    }

    fn press(&self) -> bool {
        // SAFETY: 살아 있는 칸과 이름을 준다
        Own::text("AXPress").is_some_and(|k| unsafe { (self.1.act)(self.0.raw(), k.raw()) } == 0)
    }

    fn focus(&self) {
        if let Some(k) = Own::text("AXFocused") {
            // SAFETY: 살아 있는 칸과 이름, 늘 있는 값을 준다
            unsafe { (self.1.set)(self.0.raw(), k.raw(), kCFBooleanTrue) };
        }
    }
}

/// 켜져 있는 브라우저 하나. 다른 앱이 앞에 있어도 되고, 화면을 빼앗지 않는다.
pub struct Front {
    pid: c_int,
    app: At,
}

impl Front {
    pub fn of(app: &str) -> Result<Front, Why> {
        if !super::mac_allow::control() {
            return Err(Why::Again("plop 설정 > Mac 에서 Mac 제어를 켜야 할 수 있어요.".into()));
        }
        let homes: &[&str] = match app {
            "safari" => &[
                "/Applications/Safari.app",
                "/System/Volumes/Preboot/Cryptexes/App/System/Applications/Safari.app",
                "/System/Cryptexes/App/System/Applications/Safari.app",
            ],
            _ => &["/Applications/Google Chrome.app"],
        };
        let real = |p: &Path| p.canonicalize().unwrap_or_else(|_| p.into());
        let homes: Vec<PathBuf> = homes.iter().map(|h| real(Path::new(h)).join("Contents/MacOS")).collect();
        let runs = |pid: &u32| imp::program(*pid).is_some_and(|p| homes.iter().any(|h| real(&p).starts_with(h)));
        let pid = imp::pairs().into_iter().map(|(pid, _)| pid).find(runs);
        pid.and_then(Front::by).ok_or_else(|| Why::Again("브라우저가 켜져 있지 않아요. 로그인 화면을 먼저 열어 주세요.".into()))
    }

    pub fn by(pid: u32) -> Option<Front> {
        let ax = AX.as_ref()?;
        // SAFETY: 번호만 준다. 만들어 받은 것은 Own 이 놓고, 그동안 At 이 따로 붙든다
        let app = unsafe { Own::new((ax.of)(pid as c_int)) }?;
        // SAFETY: 살아 있는 칸에 답을 기다릴 시간을 정한다
        unsafe { (ax.wait)(app.raw(), 1.0) };
        Some(Front { pid: pid as c_int, app: At(Rc::new(app), ax) })
    }
}

impl Browser for Front {
    type At = At;

    fn front(&self) -> Result<At, Why> {
        let window = self.app.at("AXFocusedWindow").or_else(|| self.app.at("AXMainWindow"));
        let calm = |w: &At| w.tag("AXSubrole") == "AXStandardWindow" && w.list("AXSheets").is_empty();
        window.filter(calm).ok_or_else(|| Why::Stop("브라우저에 확인 창이 떠 있어요. 그 창은 누르지 않아요.".into()))
    }

    fn whole(&self) -> At {
        self.app.clone()
    }

    fn down(&self) {
        const DOWN: u16 = 125;
        for press in [true, false] {
            // SAFETY: 근원 없이 만든 글쇠 하나를 그 프로그램에만 보내고 놓는다
            unsafe {
                if let Some(e) = Own::new((self.app.1.key)(std::ptr::null(), DOWN, press)) {
                    (self.app.1.post)(self.pid, e.raw());
                }
            }
            self.rest(Duration::from_millis(50));
        }
    }

    fn rest(&self, long: Duration) {
        std::thread::sleep(long);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_program_without_a_window_is_left_alone() {
        let me = Front::by(std::process::id()).expect("AX 의 함수들");
        assert!(matches!(me.front(), Err(Why::Stop(_))));
        let all = me.whole();
        assert_eq!((all.kids().len(), all.filled(), all.url(), all.same(&me.whole())), (0, 0, String::new(), true));
    }
}
