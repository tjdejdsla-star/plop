//! 알림을 눌렀을 때 윈도우가 부르는 곳(COM). plop 이 꺼져 있으면 윈도우가 `plop.exe --toast` 로 켠 뒤에 부른다.
use super::door::{Door, Word};
use super::toast::{Notice, CLSID};
use plop_core::app::A;
use std::sync::Arc;
use windows::core::{implement, IUnknown, Interface, Ref, Result, BOOL, GUID, PCWSTR};
use windows::Win32::Foundation::CLASS_E_NOAGGREGATION;
use windows::Win32::System::Com::{CoRegisterClassObject, IClassFactory, IClassFactory_Impl, CLSCTX_LOCAL_SERVER, REGCLS_MULTIPLEUSE};
use windows::Win32::UI::Notifications::{INotificationActivationCallback, INotificationActivationCallback_Impl, NOTIFICATION_USER_INPUT_DATA};

/// 듣기 시작한다. 프로그램이 끝날 때까지 둔다.
pub fn listen(core: &A, door: Arc<Door>) {
    let factory: IClassFactory = Factory { core: core.clone(), door }.into();
    // SAFETY: main 스레드(STA)에서 건다. 누름도 그 스레드의 말로 온다
    if let Err(e) = unsafe { CoRegisterClassObject(&CLSID, &factory, CLSCTX_LOCAL_SERVER, REGCLS_MULTIPLEUSE) } {
        plop_core::note!("알림을 누르는 것을 들을 수 없어요: {e}");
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
            Some((what @ ("allow" | "deny"), id)) => decide(&self.core, &self.door, id.parse().unwrap_or(0), what == "allow"),
            Some(("open", key)) => self.door.send(Word::Open(key.into())),
            _ => self.door.send(Word::Open(String::new())),
        }
        Ok(())
    }
}

/// 카드에 답한다. 저장소를 기다리느라 창이 멈추지 않게 다른 스레드에서.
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

    /// 카드 하나를 내고, press 가 답할 때까지 이 스레드의 말을 돌린다. 카드의 끝 상태를 준다.
    fn answered(limit: u64, press: impl FnOnce(i64) + Send + 'static) -> String {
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
        let end = Instant::now() + Duration::from_secs(limit + 5);
        win::run_until(|m| m.message == WM_APP && m.hwnd.is_invalid() || Instant::now() > end);
        toast::clear(&[format!("ask-{id}")]);
        core.store.ask(id).unwrap().s("status").to_string()
    }

    /// 윈도우가 부르는 길(COM)을 그대로 지나간다.
    #[test]
    fn a_button_on_the_notice_answers_the_card() {
        let status = answered(20, |id| {
            // SAFETY: 이 스레드에서 켜고, 윈도우가 하듯 이름으로 찾아 부른다
            unsafe {
                CoInitializeEx(None, COINIT_MULTITHREADED).unwrap();
                let ear: INotificationActivationCallback = CoCreateInstance(&CLSID, None, CLSCTX_LOCAL_SERVER).unwrap();
                let args = windows::core::HSTRING::from(format!("deny={id}"));
                ear.Activate(windows::core::w!("plop.app"), &args, &[]).unwrap();
            }
        });
        assert_eq!(status, "denied");
    }

    /// 화면에 뜬 진짜 알림의 "허용"을 누군가(installer/press.ps1) 누른다.
    #[test]
    #[ignore = "누르는 쪽이 있어야 한다"]
    fn someone_presses_allow() {
        assert_eq!(answered(60, |_| {}), "allowed");
    }
}
