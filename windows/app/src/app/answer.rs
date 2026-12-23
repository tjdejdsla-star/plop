//! 알림을 눌렀을 때 윈도우가 부르는 곳(COM). plop 이 꺼져 있으면 윈도우가 `plop.exe --toast` 로 켠 뒤에 부른다.
use super::door::{Door, Word};
use super::toast::{Notice, CLSID};
use plop_core::app::A;
use plop_core::guard;
use std::sync::Arc;
use windows::core::{implement, IUnknown, Interface, Ref, Result, BOOL, GUID, PCWSTR};
use windows::Win32::Foundation::{CLASS_E_NOAGGREGATION, E_FAIL};
use windows::Win32::System::Com::{CoIncrementMTAUsage, CoRegisterClassObject, IClassFactory, IClassFactory_Impl, CLSCTX_LOCAL_SERVER, REGCLS_MULTIPLEUSE};
use windows::Win32::System::Rpc::{RpcServerInqCallAttributesW, RPC_CALL_ATTRIBUTES_V2_W, RPC_QUERY_CLIENT_PID, RPC_S_NO_CALL_ACTIVE, RPC_S_OK};
use windows::Win32::UI::Notifications::{INotificationActivationCallback, INotificationActivationCallback_Impl, NOTIFICATION_USER_INPUT_DATA};

/// 듣기 시작한다. 프로그램이 끝날 때까지 둔다.
/// main 스레드(STA)에 걸면 부름이 창의 말로 바뀌어 와서 누가 불렀는지 알 수 없다. 그래서 따로 부름을 바로 받는 자리(MTA)에 건다.
pub fn listen(core: &A, door: Arc<Door>) {
    let core = core.clone();
    let hung = std::thread::spawn(move || {
        let factory: IClassFactory = Factory { core, door }.into();
        // SAFETY: MTA 를 켜 두면 COM 을 켜지 않은 이 스레드가 거기 든다. 스레드가 끝나도 MTA 와 건 것은 남는다
        unsafe {
            CoIncrementMTAUsage()?;
            CoRegisterClassObject(&CLSID, &factory, CLSCTX_LOCAL_SERVER, REGCLS_MULTIPLEUSE)
        }
    });
    if let Err(e) = hung.join().unwrap_or_else(|_| Err(E_FAIL.into())) {
        plop_core::note!("알림을 누르는 것을 들을 수 없어요: {e}");
    }
}

/// 지금 듣는 부름을 한 프로그램의 번호. 이 프로그램 안에서 불렀으면 제 번호.
fn caller() -> Option<u32> {
    let mut a = RPC_CALL_ATTRIBUTES_V2_W { Version: 2, Flags: RPC_QUERY_CLIENT_PID, ..Default::default() };
    // SAFETY: 판과 물을 것을 적은 구조체를 채우게 한다
    match unsafe { RpcServerInqCallAttributesW(None, std::ptr::from_mut(&mut a).cast()) } {
        RPC_S_OK => Some(a.ClientPID.0 as usize as u32),
        RPC_S_NO_CALL_ACTIVE => Some(std::process::id()),
        _ => None,
    }
}

#[implement(IClassFactory)]
struct Factory {
    core: A,
    door: Arc<Door>,
}

impl IClassFactory_Impl for Factory_Impl {
    fn CreateInstance(&self, outer: Ref<IUnknown>, iid: *const GUID, object: *mut *mut core::ffi::c_void) -> Result<()> {
        if outer.is_some() {
            return Err(CLASS_E_NOAGGREGATION.into());
        }
        let ear: INotificationActivationCallback = Ear { core: self.core.clone(), door: self.door.clone() }.into();
        // SAFETY: 윈도우가 준 종류와 받을 자리
        unsafe { ear.query(iid, object).ok() }
    }

    fn LockServer(&self, _: BOOL) -> Result<()> {
        Ok(())
    }
}

#[implement(INotificationActivationCallback)]
struct Ear {
    core: A,
    door: Arc<Door>,
}

impl INotificationActivationCallback_Impl for Ear_Impl {
    fn Activate(&self, _app: &PCWSTR, args: &PCWSTR, _data: *const NOTIFICATION_USER_INPUT_DATA, _count: u32) -> Result<()> {
        // SAFETY: 부르는 동안 살아 있는 글
        let args = unsafe { args.to_string() }.unwrap_or_default();
        match args.split_once('=') {
            Some((what @ ("allow" | "deny"), id)) => {
                let id = id.parse().unwrap_or(0);
                // 맡긴 일이 이 길로 제 카드를 누르지 못하게 한다(guard). 누구인지 모르면 화면에서 답하게 한다
                if caller().is_some_and(|pid| !guard::is_job(&self.core, pid)) {
                    decide(&self.core, &self.door, id, what == "allow");
                } else {
                    plop_core::note!("알림의 답을 받지 않고 화면을 열었어요(확인 {id})");
                    self.door.send(Word::Open(format!("ask:{id}")));
                }
            }
            Some(("open", key)) => self.door.send(Word::Open(key.into())),
            _ => self.door.send(Word::Open(String::new())),
        }
        Ok(())
    }
}

/// 카드에 답한다. 이번 한 번만 허용한다: 늘 허용하는 것은 무엇을 허용하는지 다 보이는 화면에서만 고른다.
/// 저장소를 기다리느라 윈도우를 붙잡아 두지 않게 다른 스레드에서.
fn decide(core: &A, door: &Arc<Door>, id: i64, allow: bool) {
    let (core, door) = (core.clone(), door.clone());
    core.rt.clone().spawn_blocking(move || {
        if core.store.decide(id, allow, None) {
            plop_core::work::kick(&core);
        } else {
            door.send(Word::Notice(Notice::plain("이미 답했거나 시간이 지난 확인이에요.")));
        }
    });
}

#[cfg(test)]
mod tests {
    use super::super::manner::Manner;
    use super::super::{toast, win};
    use super::*;
    use plop_core::app::App;
    use plop_core::store::NewAsk;
    use std::time::{Duration, Instant};
    use windows::Win32::System::Com::{CoCreateInstance, CoInitializeEx, COINIT_APARTMENTTHREADED, COINIT_MULTITHREADED};
    use windows::Win32::UI::WindowsAndMessaging::{PostThreadMessageW, WM_APP};

    /// 카드 하나를 내고, press 가 답할 때까지 이 스레드의 말을 돌린다. 카드의 끝 상태와 창 쪽에 온 말을 준다.
    fn answered(limit: u64, press: impl FnOnce(i64) + Send + 'static) -> (String, Vec<Word>) {
        let rt = tokio::runtime::Builder::new_multi_thread().worker_threads(1).enable_all().build().unwrap();
        let box_ = std::env::temp_dir().join(format!("plop-answer-{}-{limit}", std::process::id()));
        plop_core::conf::use_data(&box_.join("data"));
        let core = App::new(rt.handle().clone()).unwrap();
        // SAFETY: 이 시험의 스레드에서 켜고 듣는다
        let me = unsafe {
            CoInitializeEx(None, COINIT_APARTMENTTHREADED).unwrap();
            windows::Win32::System::Threading::GetCurrentThreadId()
        };
        let door = Arc::<Door>::default();
        toast::register();
        listen(&core, door.clone());
        let id = core.store.add_ask(NewAsk {
            kind: "명령".into(),
            title: "명령을 실행할까요?".into(),
            what: "git status".into(),
            from: "시험".into(),
            ..Default::default()
        });
        toast::show(&Notice::new(
            "ask",
            "명령을 실행할까요?",
            "git status",
            &serde_json::json!({"id": id, "kind": "명령", "level": 1, "open": format!("ask:{id}"), "nid": format!("ask-{id}")}),
            Manner { pop: true, sound: false },
        ));
        std::thread::spawn(move || press(id));
        let store = core.clone();
        std::thread::spawn(move || {
            store.store.wait_ask(id, limit as f64);
            // SAFETY: 말 돌리기를 끝내라는 말만 보낸다
            let _ = unsafe { PostThreadMessageW(me, WM_APP, Default::default(), Default::default()) };
        });
        let late = Instant::now() + Duration::from_secs(limit + 5);
        win::run_until(|m| m.message == WM_APP && m.hwnd.is_invalid() || Instant::now() > late);
        toast::clear(&[format!("ask-{id}")]);
        (core.store.ask(id).unwrap().s("status").to_string(), std::iter::from_fn(|| door.take()).collect())
    }

    /// 윈도우가 하듯 이름(CLSID)으로 찾아 부른다.
    fn press(args: &str) {
        // SAFETY: 이 스레드에서 켜고 부른다. 글은 부르는 동안 살아 있다
        unsafe {
            CoInitializeEx(None, COINIT_MULTITHREADED).unwrap();
            let ear: INotificationActivationCallback = CoCreateInstance(&CLSID, None, CLSCTX_LOCAL_SERVER).unwrap();
            ear.Activate(windows::core::w!("plop.app"), &windows::core::HSTRING::from(args), &[]).unwrap();
        }
    }

    /// 이 시험이 plop 이고, 따로 띄운 자식이 plop 이 맡긴 일이다. 일이 누른 '허용'은 받지 않고 화면만 연다. 그 뒤에 누른 '거절'은 받는다.
    #[test]
    fn a_person_can_press_the_button_and_a_job_cannot() {
        let (status, words) = answered(30, |id| {
            let job = std::process::Command::new(std::env::current_exe().unwrap())
                .args(["--ignored", "--exact", "app::answer::tests::press_from_another_program"])
                .env("PLOP_TEST_PRESS", format!("allow={id}"))
                .status();
            assert!(job.unwrap().success());
            press(&format!("deny={id}"));
        });
        assert_eq!(status, "denied");
        assert!(words.iter().any(|w| matches!(w, Word::Open(key) if key.starts_with("ask:"))));
    }

    #[test]
    #[ignore = "위의 시험이 따로 띄운다"]
    fn press_from_another_program() {
        if let Ok(args) = std::env::var("PLOP_TEST_PRESS") {
            press(&args);
        }
    }

    /// 화면에 뜬 진짜 알림의 "허용"을 누군가(installer/press.ps1) 누른다.
    #[test]
    #[ignore = "누르는 쪽이 있어야 한다"]
    fn someone_presses_allow() {
        assert_eq!(answered(60, |_| {}).0, "allowed");
    }
}
