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
