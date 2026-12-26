//! 화면(WebView2). 창 안에 plop 의 웹 화면을 띄우고, 창이 닫히면 브라우저 프로그램까지 모두 내린다.
//! 뜨기까지는 두 번(환경, 화면) 기다리고, 그 답은 main 스레드로 온다.
use super::drop::Seat;
use super::look::Look;
use super::{menu, zoom};
use plop_core::app::A;
use plop_core::peers::screen;
use plop_core::util::{parse, st};
use serde_json::Value;
use std::cell::{Cell, RefCell};
use std::rc::Rc;
use std::time::Instant;
use webview2_com::Microsoft::Web::WebView2::Win32::*;
use webview2_com::*;
use windows::core::{Interface, Result, HSTRING, PCWSTR, PWSTR};
use windows::Win32::Foundation::{E_FAIL, HWND, RECT};

/// 화면이 창에 알리는 것.
pub enum Said {
    /// 화면 글을 다 읽었다. 곧 그린다
    Loaded,
    /// 화면이 바뀐다. 다른 컴퓨터의 plop 이면 그 이름
    At(Option<String>),
    /// 첫 그림을 그렸다. 이제 드러내도 된다. 홈이면 물방울의 자리
    Drawn(Option<Seat>),
    Look(Look),
    /// 사람이 화면을 키우거나 줄였다
    Zoom(f64),
    /// 화면이 스스로 닫으려 한다
    Close,
    /// 브라우저 프로그램이 죽었다. 새로 띄워야 한다
    Gone,
    /// 띄우지 못했다
    Broken(String),
}

struct Kit {
    controller: ICoreWebView2Controller,
    web: ICoreWebView2,
}

pub struct View {
    hwnd: HWND,
    /// 설치 파일이 브라우저를 미리 데울 때(warm.rs)는 몸통이 없다
    core: Option<A>,
    /// 화면이 뜨면 갈 주소
    to: RefCell<String>,
    back: Look,
    zoom: f64,
    kit: RefCell<Option<Kit>>,
    said: Box<dyn Fn(Said)>,
    /// 드러냈나. 그리기 앞에는 창 옆에 비켜 둔다. 숨겨 두면(SetIsVisible) 브라우저가 그리지 않아, 드러낸 뒤에야 그리기 시작한다
    shown: Cell<bool>,
    /// 어디서 오래 걸리는지 기록에 남긴다
    born: Instant,
    steps: Cell<[u128; 3]>,
}

/// 우리 화면만 띄우므로 바깥 주소를 살피는 것은 끈다(주소가 바깥으로 나가지 않고, 메모리도 덜 쓴다).
const ARGS: &str = "--disable-features=msSmartScreenProtection,msWebOOUI,msPdfOOUI --disable-background-networking --disable-component-update";

/// 제목 막대와 맞닿는 빛깔이 바뀔 때마다, 그리고 첫 그림을 그렸을 때 창에 알린다. 화면은 창이 있는지 몰라도 된다.
/// 맨 위 가운데에서 바깥으로 나가며 처음 만나는, 비치지 않는 바탕이 그 빛깔이다. 서서히 바뀌는 화면이 있어 조금 뒤에 한 번 더 본다.
const WATCH: &str = r"(() => {
  if (top !== self) return;
  let told, now, later, drawn;
  const back = () => {
    for (let e = document.elementFromPoint(innerWidth / 2, 1) || document.body; e; e = e.parentElement) {
      const c = getComputedStyle(e).backgroundColor;
      if (c.startsWith('rgb(')) return c;
    }
  };
  const tell = () => {
    const c = back();
    if (c && c !== told) chrome.webview.postMessage({type: 'look', back: told = c});
  };
  const soon = () => {
    clearTimeout(now); clearTimeout(later);
    now = setTimeout(tell, 30); later = setTimeout(tell, 500);
  };
  const find = r => {
    for (const e of r.querySelectorAll('*')) {
      const got = e.shadowRoot && (e.shadowRoot.querySelector('#home-drop') || find(e.shadowRoot));
      if (got) return got;
    }
  };
  // .42 는 자리의 너비에 대한 물방울의 반지름(server/web/desktop/home.js 의 place)
  const drop = () => {
    const r = find(document)?.getBoundingClientRect(), d = devicePixelRatio;
    return r?.width ? {x: (r.x + r.width / 2) * d, y: (r.y + r.height / 2) * d, r: r.width * .42 * d} : null;
  };
  const draw = () => {
    if (drawn || document.documentElement.hasAttribute('data-studio-wait')) return;
    drawn = true;
    requestAnimationFrame(() => requestAnimationFrame(() => chrome.webview.postMessage({type: 'drawn', drop: drop()})));
  };
  addEventListener('DOMContentLoaded', () => {
    soon(); draw();
    const watch = new MutationObserver(() => { soon(); draw(); });
    for (const e of [document.documentElement, document.body]) watch.observe(e, {attributes: true, attributeFilter: ['class', 'data-pc', 'data-studio-wait']});
  });
  addEventListener('load', soon);
  matchMedia('(prefers-color-scheme: dark)').addEventListener('change', soon);
})()";

impl View {
    /// 띄우기 시작한다. 첫 그림을 그리면 Said::Drawn 이 온다.
    pub fn open(hwnd: HWND, core: Option<&A>, to: String, (back, zoom): (Look, f64), said: impl Fn(Said) + 'static) -> Rc<View> {
        let v = Rc::new(View {
            hwnd,
            core: core.cloned(),
            to: RefCell::new(to),
            back,
            zoom,
            kit: RefCell::default(),
            said: Box::new(said),
            shown: Cell::new(false),
            born: Instant::now(),
            steps: Cell::default(),
        });
        if let Err(e) = v.environment() {
            v.broken(e);
        }
        v
    }

    fn broken(&self, e: windows::core::Error) {
        (self.said)(Said::Broken(format!("{:#x}", e.code().0)));
    }

    fn step(&self, n: usize) {
        let mut s = self.steps.get();
        s[n] = self.born.elapsed().as_millis();
        self.steps.set(s);
    }

    fn environment(self: &Rc<Self>) -> Result<()> {
        let folder = HSTRING::from(plop_core::conf::data().with_file_name("webview").as_path());
        let me = Rc::downgrade(self);
        let done = CreateCoreWebView2EnvironmentCompletedHandler::create(Box::new(move |r, env| {
            let Some(v) = me.upgrade() else { return Ok(()) };
            v.step(0);
            if let Err(e) = r.and_then(|_| v.controller(&env.ok_or(E_FAIL)?)) {
                v.broken(e);
            }
            Ok(())
        }));
        let options = CoreWebView2EnvironmentOptions::default();
        // SAFETY: 우리만 쥐고 있는 새 구조체다. 글들은 부르는 동안 살아 있다
        unsafe {
            options.set_additional_browser_arguments(ARGS.into());
            options.set_scroll_bar_style(COREWEBVIEW2_SCROLLBAR_STYLE_FLUENT_OVERLAY); // 굴릴 때만 얇게 보인다. 늘 자리를 차지하면 화면이 한쪽으로 밀린다
            let options: ICoreWebView2EnvironmentOptions = options.into();
            CreateCoreWebView2EnvironmentWithOptions(PCWSTR::null(), &folder, &options, &done)
        }
    }

    fn controller(self: &Rc<Self>, env: &ICoreWebView2Environment) -> Result<()> {
        let me = Rc::downgrade(self);
        let done = CreateCoreWebView2ControllerCompletedHandler::create(Box::new(move |r, c| {
            let c = r.and_then(|_| c.ok_or(E_FAIL.into()));
            match (me.upgrade(), c) {
                (Some(v), Ok(c)) => {
                    v.step(1);
                    if let Err(e) = v.fit_out(c) {
                        v.broken(e);
                    }
                }
                (Some(v), Err(e)) => v.broken(e),
                // SAFETY: 뜨는 사이에 창이 닫혔다. 받은 화면을 바로 내린다
                (None, Ok(c)) => drop(unsafe { c.Close() }),
                (None, Err(_)) => {}
            }
            Ok(())
        }));
        // SAFETY: 살아 있는 창의 손잡이
        unsafe { env.CreateCoreWebView2Controller(self.hwnd, &done) }
    }

    /// 화면이 생겼다: 다듬고, 귀를 달고, 첫 주소로 보낸다.
    fn fit_out(self: &Rc<Self>, controller: ICoreWebView2Controller) -> Result<()> {
        // SAFETY: main 스레드에서 받은 화면을 main 스레드에서 쓴다. 아래의 모든 부름이 같다
        let web = unsafe { controller.CoreWebView2()? };
        let (r, g, b) = self.back.back;
        unsafe {
            controller.cast::<ICoreWebView2Controller2>()?.SetDefaultBackgroundColor(COREWEBVIEW2_COLOR { A: 255, R: r, G: g, B: b })?;
            settings(&web)?;
            let say = self.teller();
            zoom::listen(&controller, self.zoom, move |z| say(Said::Zoom(z)))?;
            web.AddScriptToExecuteOnDocumentCreated(&HSTRING::from(WATCH), None)?;
        }
        self.listen(&web)?;
        *self.kit.borrow_mut() = Some(Kit { controller, web });
        self.fit(super::win::inside(self.hwnd));
        let to = self.to.take();
        self.go(&to);
        self.focus();
        Ok(())
    }

    /// 화면에서 오는 말에 귀를 단다. 귀는 화면과 함께 없어지므로 떼어 내는 번호(t)는 쓰지 않는다.
    fn listen(self: &Rc<Self>, web: &ICoreWebView2) -> Result<()> {
        let mut t = 0i64;
        self.keep_inside(web)?;
        self.time(web)?;
        self.hear_page(web)?;
        self.hear_crash(web)?;
        // SAFETY: main 스레드에서 살아 있는 화면에 귀를 단다
        unsafe {
            web.add_PermissionRequested(&PermissionRequestedEventHandler::create(Box::new(|_, a| a.map_or(Ok(()), |a| permission(&a)))), &mut t)?;
            menu::trim(web, &mut t)
        }
    }

    /// 화면이 아직 있을 때만 창에 말한다.
    fn teller(self: &Rc<Self>) -> impl Fn(Said) + Clone + 'static {
        let me = Rc::downgrade(self);
        move |s| {
            if let Some(v) = me.upgrade() {
                (v.said)(s)
            }
        }
    }

    /// 창 안에는 이 PC 와 붙여 둔 컴퓨터의 plop 만 있다. 다른 주소는 쓰던 브라우저로 보낸다.
    fn keep_inside(self: &Rc<Self>, web: &ICoreWebView2) -> Result<()> {
        let mut t = 0i64;
        let (home, core, say) = (self.core.as_ref().map(|c| c.url() + "/"), self.core.clone(), self.teller());
        let going = NavigationStartingEventHandler::create(Box::new(move |_, a| {
            let Some(a) = a else { return Ok(()) };
            // SAFETY: 받은 것에서 주소를 읽고 막는다. 글은 read 가 옮겨 적고 돌려준다
            let uri = read(|p| unsafe { a.Uri(p) });
            match core.as_ref().and_then(|c| screen::at(c, &uri)) {
                None if uri.starts_with("about:") => {}
                None if !home.as_ref().is_some_and(|h| uri.starts_with(h)) => {
                    unsafe { a.SetCancel(true)? };
                    outside(core.as_ref(), &uri);
                }
                far => say(Said::At(far)),
            }
            Ok(())
        }));
        let core = self.core.clone();
        let fresh = NewWindowRequestedEventHandler::create(Box::new(move |_, a| {
            let Some(a) = a else { return Ok(()) };
            // SAFETY: 위와 같다
            unsafe { a.SetHandled(true)? };
            outside(core.as_ref(), &read(|p| unsafe { a.Uri(p) }));
            Ok(())
        }));
        // SAFETY: main 스레드에서 살아 있는 화면에 귀를 단다
        unsafe {
            web.add_NavigationStarting(&going, &mut t)?;
            web.add_NewWindowRequested(&fresh, &mut t)
        }
    }

    /// 화면 글을 다 읽은 때를 듣는다.
    fn time(self: &Rc<Self>, web: &ICoreWebView2) -> Result<()> {
        let mut t = 0i64;
        let me = Rc::downgrade(self);
        let words = DOMContentLoadedEventHandler::create(Box::new(move |_, _| {
            if let Some(v) = me.upgrade() {
                v.step(2);
            }
            Ok(())
        }));
        let say = self.teller();
        let whole = NavigationCompletedEventHandler::create(Box::new(move |_, _| {
            say(Said::Loaded);
            Ok(())
        }));
        // SAFETY: main 스레드에서 살아 있는 화면에 귀를 단다
        unsafe {
            web.cast::<ICoreWebView2_2>()?.add_DOMContentLoaded(&words, &mut t)?;
            web.add_NavigationCompleted(&whole, &mut t)
        }
    }

    /// WATCH 가 보내는 빛깔과, 화면이 스스로 닫는 것(window.close).
    fn hear_page(self: &Rc<Self>, web: &ICoreWebView2) -> Result<()> {
        let mut t = 0i64;
        let say = self.teller();
        let words = WebMessageReceivedEventHandler::create(Box::new(move |_, a| {
            let Some(a) = a else { return Ok(()) };
            // SAFETY: 글은 read 가 옮겨 적고 돌려준다
            let v: Value = parse(&read(|p| unsafe { a.WebMessageAsJson(p) }));
            match st(&v["type"]) {
                "drawn" => say(Said::Drawn(Seat::read(&v["drop"]))),
                "look" => Look::read(&v).into_iter().for_each(|look| say(Said::Look(look))),
                _ => {}
            }
            Ok(())
        }));
        let say = self.teller();
        let close = WindowCloseRequestedEventHandler::create(Box::new(move |_, _| {
            say(Said::Close);
            Ok(())
        }));
        // SAFETY: main 스레드에서 살아 있는 화면에 귀를 단다
        unsafe {
            web.add_WebMessageReceived(&words, &mut t)?;
            web.add_WindowCloseRequested(&close, &mut t)
        }
    }

    /// 브라우저 프로그램이 죽으면 새로 띄우고, 그리는 프로그램만 멈추면 다시 읽는다. 나머지는 브라우저가 스스로 되살린다.
    fn hear_crash(self: &Rc<Self>, web: &ICoreWebView2) -> Result<()> {
        let mut t = 0i64;
        let say = self.teller();
        let crash = ProcessFailedEventHandler::create(Box::new(move |web, a| {
            let mut kind = COREWEBVIEW2_PROCESS_FAILED_KIND_BROWSER_PROCESS_EXITED;
            if let Some(a) = a {
                // SAFETY: 받은 것에서 종류를 읽는다
                unsafe { a.ProcessFailedKind(&mut kind)? };
            }
            plop_core::note!("화면 프로그램이 멈췄어요({})", kind.0);
            match (kind, web) {
                (COREWEBVIEW2_PROCESS_FAILED_KIND_BROWSER_PROCESS_EXITED, _) => say(Said::Gone),
                (COREWEBVIEW2_PROCESS_FAILED_KIND_RENDER_PROCESS_EXITED | COREWEBVIEW2_PROCESS_FAILED_KIND_RENDER_PROCESS_UNRESPONSIVE, Some(w)) => {
                    // SAFETY: 귀를 단 바로 그 화면
                    unsafe { w.Reload()? }
                }
                _ => {}
            }
            Ok(())
        }));
        // SAFETY: main 스레드에서 살아 있는 화면에 귀를 단다
        unsafe { web.add_ProcessFailed(&crash, &mut t) }
    }

    /// 그 주소로 간다. 이미 떠 있는 화면이면 주소 끝(#open=…)만 보고 옮긴다.
    pub fn go(&self, to: &str) {
        let kit = self.kit.borrow();
        let Some(k) = kit.as_ref() else {
            *self.to.borrow_mut() = to.into();
            return;
        };
        // SAFETY: 글이 부르는 동안 살아 있다
        let _ = unsafe { k.web.Navigate(&HSTRING::from(to)) };
    }

    pub fn fit(&self, r: RECT) {
        let aside = if self.shown.get() { 0 } else { r.right - r.left };
        if let Some(k) = self.kit.borrow().as_ref() {
            // SAFETY: 살아 있는 화면
            let _ = unsafe { k.controller.SetBounds(RECT { left: r.left + aside, right: r.right + aside, ..r }) };
        }
    }

    /// 비켜 둔 화면을 창에 들인다. 여기까지 걸린 시간을 나눠 적은 글을 준다.
    pub fn reveal(&self, room: RECT) -> String {
        self.shown.set(true);
        self.fit(room);
        let [browser, screen, words] = self.steps.get();
        format!("브라우저 {browser}, 자리 {screen}, 글 {words}")
    }

    pub fn moved(&self) {
        if let Some(k) = self.kit.borrow().as_ref() {
            // SAFETY: 살아 있는 화면
            let _ = unsafe { k.controller.NotifyParentWindowPositionChanged() };
        }
    }

    /// 접혀 있는 동안은 그리지 않고 메모리도 줄인다.
    pub fn show(&self, on: bool) {
        if let Some(k) = self.kit.borrow().as_ref() {
            let level = if on { COREWEBVIEW2_MEMORY_USAGE_TARGET_LEVEL_NORMAL } else { COREWEBVIEW2_MEMORY_USAGE_TARGET_LEVEL_LOW };
            // SAFETY: 살아 있는 화면
            unsafe {
                let _ = k.controller.SetIsVisible(on);
                let _ = k.web.cast::<ICoreWebView2_19>().and_then(|w| w.SetMemoryUsageTargetLevel(level));
            }
        }
    }

    pub fn focus(&self) {
        if let Some(k) = self.kit.borrow().as_ref() {
            // SAFETY: 살아 있는 화면
            let _ = unsafe { k.controller.MoveFocus(COREWEBVIEW2_MOVE_FOCUS_REASON_PROGRAMMATIC) };
        }
    }

    /// 화면을 내린다. 브라우저 프로그램도 함께 끝난다.
    pub fn close(&self) {
        if let Some(k) = self.kit.take() {
            // SAFETY: 마지막으로 부른다
            let _ = unsafe { k.controller.Close() };
        }
    }
}

/// 브라우저 같은 것(주소로 가기, 찾기, 저장한 비밀번호 …)을 끈다.
unsafe fn settings(web: &ICoreWebView2) -> Result<()> {
    let s = web.Settings()?;
    s.SetIsStatusBarEnabled(false)?;
    s.SetAreDevToolsEnabled(std::env::var_os("PLOP_DEV").is_some())?;
    s.cast::<ICoreWebView2Settings3>()?.SetAreBrowserAcceleratorKeysEnabled(false)?;
    let fill = s.cast::<ICoreWebView2Settings4>()?;
    fill.SetIsPasswordAutosaveEnabled(false)?;
    fill.SetIsGeneralAutofillEnabled(false)?;
    s.cast::<ICoreWebView2Settings6>()?.SetIsSwipeNavigationEnabled(false)
}

/// 우리 화면만 띄우므로 마이크(말로 쓰기)와 클립보드는 묻지 않는다. 알림은 윈도우 것으로 하므로 막는다. 나머지는 브라우저가 묻는다.
fn permission(a: &ICoreWebView2PermissionRequestedEventArgs) -> Result<()> {
    let mut kind = COREWEBVIEW2_PERMISSION_KIND_UNKNOWN_PERMISSION;
    // SAFETY: 물음의 종류를 읽고 답을 적는다
    unsafe {
        a.PermissionKind(&mut kind)?;
        match kind {
            COREWEBVIEW2_PERMISSION_KIND_MICROPHONE | COREWEBVIEW2_PERMISSION_KIND_CLIPBOARD_READ => a.SetState(COREWEBVIEW2_PERMISSION_STATE_ALLOW),
            COREWEBVIEW2_PERMISSION_KIND_NOTIFICATIONS => a.SetState(COREWEBVIEW2_PERMISSION_STATE_DENY),
            _ => Ok(()),
        }
    }
}

/// WebView2 가 마련해 준 글을 받는다. 못 받으면 "".
pub fn read(f: impl FnOnce(*mut PWSTR) -> Result<()>) -> String {
    let mut p = PWSTR::null();
    match f(&mut p) {
        Ok(()) => take_pwstr(p),
        Err(_) => String::new(),
    }
}

/// 바깥 주소는 쓰던 브라우저로. 파일이나 다른 프로그램을 부르는 주소는 열지 않는다.
fn outside(core: Option<&A>, uri: &str) {
    let lent = core.and_then(|c| screen::lend(c, uri)); // 다른 컴퓨터의 화면이면 그 브라우저도 들어갈 수 있는 주소로
    let uri = lent.as_deref().unwrap_or(uri);
    if ["http://", "https://", "mailto:"].iter().any(|p| uri.starts_with(p)) {
        if let Err(e) = plop_core::os::open(uri) {
            plop_core::note!("바깥 주소를 열지 못했어요: {e}");
        }
    }
}
