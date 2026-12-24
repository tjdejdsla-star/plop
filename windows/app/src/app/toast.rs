//! 윈도우 알림(토스트). 허용 카드는 알림에서 바로 허용하거나 거절할 수 있고, 누르면 그 자리로 창이 열린다.
//!
//! 설치하지 않고 켠 것도 알림을 낼 수 있게 이름(AUMID)과 누름을 듣는 곳(CLSID)을 켤 때마다 레지스트리에 적는다.
//! 그래서 시작 메뉴의 바로 가기가 없어도 되고, 폴더를 옮겨도 다음에 켤 때 맞춰진다.
use super::door::{Door, Word};
use super::keys;
use super::manner::{self, Manner};
use super::spot::Spot;
use plop_core::app::A;
use plop_core::peers::watch::{self, News};
use plop_core::util::{cut, int, now, one_line, st};
use plop_core::{i18n, notice, os, permissions, push};
use serde_json::{json, Value};
use std::sync::Arc;
use windows::core::{Result, HSTRING};
use windows::Data::Xml::Dom::XmlDocument;
use windows::Win32::Foundation::WPN_E_PLATFORM_UNAVAILABLE;
use windows::UI::Notifications::{NotificationSetting, ToastNotification, ToastNotificationManager};

const AUMID: &str = "plop.app";
const GROUP: &str = "plop";
/// 알림을 누르면 윈도우가 부르는 곳(answer.rs)
pub const CLSID: windows::core::GUID = windows::core::GUID::from_u128(0x5d0f6c3a_7e0b_4a58_9b63_2f1c8a47e911);
const LOGO: &[u8] = include_bytes!("../../resources/plop.png");

pub struct Notice {
    /// 거둘 때 쓰는 이름("ask-12")
    pub id: String,
    title: String,
    text: String,
    /// 누르면 갈 자리(적는 법은 spot.rs)
    open: String,
    /// 다른 컴퓨터의 소식이면 그 이름
    pub place: Option<String>,
    /// 알림에서 바로 답할 수 있는 카드 번호
    ask: Option<i64>,
    manner: Manner,
}

impl Notice {
    pub fn new(kind: &str, title: &str, text: &str, extra: &Value, manner: Manner) -> Notice {
        let ask = (kind == "ask" && !permissions::look_first(st(&extra["kind"]))).then(|| int(&extra["id"])).filter(|id| *id > 0);
        // 잠금 화면에도 보이므로 명령 원문 대신 쉬운 말이 있으면 그것만
        let text = if st(&extra["say"]).is_empty() { text } else { st(&extra["say"]) };
        Notice {
            id: st(&extra["nid"]).into(),
            title: cut(&one_line(&i18n::note(title)), 80),
            text: cut(&one_line(&i18n::note(text)), 200),
            open: st(&extra["open"]).into(),
            place: None,
            ask,
            manner,
        }
    }

    /// 무엇이 왔는지만 남긴다. 무엇을 묻는지 안 보이는 채로 허용할 수는 없어 단추도 뺀다.
    fn covered(self, kind: &str) -> Notice {
        if kind == "night" {
            return self;
        }
        let (title, text) = push::hidden(kind, self.title);
        Notice { title: i18n::note(&title), text: i18n::note(&text), ask: None, ..self }
    }

    pub fn plain(text: &str) -> Notice {
        Notice {
            id: String::new(),
            title: "plop".into(),
            text: i18n::note(text),
            open: String::new(),
            place: None,
            ask: None,
            manner: Manner { pop: true, sound: false },
        }
    }

    /// 창에서 쓰고 있는 다른 컴퓨터의 소식. 답은 그 화면에서 하므로 단추가 없다.
    fn far(core: &A, n: News) -> Notice {
        let (kind, level) = if n.mine { ("ask", 1) } else { ("done", 4) };
        let text = if n.sub.is_empty() { n.place.clone() } else { format!("{} · {}", n.place, n.sub) };
        let extra = json!({"nid": n.nid, "level": level, "open": Spot::far(&n.place, &format!("thread:{}", n.thread))});
        let manner = manner::of(core, kind, &extra);
        Notice { place: Some(n.place), ..Notice::new(kind, &n.title, &text, &extra, manner) }.fit_for_now(kind)
    }

    /// 화면이 잠겨 있고 가리기로 했으면 내용을 뺀다.
    fn fit_for_now(self, kind: &str) -> Notice {
        if notice::prefs().hide && os::locked() {
            self.covered(kind)
        } else {
            self
        }
    }

    fn xml(&self) -> String {
        let mut buttons = String::new();
        if let Some(id) = self.ask {
            for (word, what) in [("허용", "allow"), ("거절", "deny")] {
                buttons += &format!("<action content=\"{}\" arguments=\"{what}={id}\" activationType=\"background\"/>", safe(&i18n::note(word)));
            }
        }
        format!(
            "<toast launch=\"open={}\" duration=\"{}\"><visual><binding template=\"ToastGeneric\"><text>{}</text><text>{}</text></binding></visual><actions>{buttons}</actions><audio silent=\"{}\"/></toast>",
            safe(&self.open),
            if self.ask.is_some() { "long" } else { "short" },
            safe(&self.title),
            safe(&self.text),
            !self.manner.sound,
        )
    }
}

/// XML 안에 넣을 수 있는 글로.
fn safe(s: &str) -> String {
    let mut out = String::with_capacity(s.len());
    for c in s.chars() {
        match c {
            '&' => out += "&amp;",
            '<' => out += "&lt;",
            '>' => out += "&gt;",
            '"' => out += "&quot;",
            '\'' => out += "&apos;",
            c if c.is_control() => out.push(' '),
            c => out.push(c),
        }
    }
    out
}

/// 이름과 그림, 누름을 듣는 곳을 윈도우에 알린다.
pub fn register() {
    let id = format!("{{{CLSID:?}}}");
    let name = format!(r"Software\Classes\AppUserModelId\{AUMID}");
    let logo = plop_core::conf::data().with_file_name("plop.png");
    if std::fs::metadata(&logo).map(|m| m.len()).unwrap_or(0) != LOGO.len() as u64 {
        if let Err(e) = plop_core::util::write_file(&logo, LOGO) {
            plop_core::note!("알림에 쓸 그림을 두지 못했어요: {e}");
        }
    }
    let Ok(exe) = std::env::current_exe() else { return };
    let ok = keys::set_text(&name, "DisplayName", "plop")
        && keys::set_text(&name, "IconUri", &logo.to_string_lossy())
        && keys::set_text(&name, "CustomActivator", &id)
        && keys::set_text(&format!(r"Software\Classes\CLSID\{id}\LocalServer32"), "", &format!("\"{}\" --toast", exe.display()));
    if !ok {
        plop_core::note!("알림에 쓸 이름을 적지 못했어요");
    }
}

/// 몸통이 내는 알림을 창 쪽으로 넘긴다. 내 차례의 수도 그때마다 다시 센다.
pub fn hook(core: &A, door: Arc<Door>) {
    door.send(Word::Turns(turns(core)));
    hook_far(core, door.clone());
    let app = Arc::downgrade(core);
    core.store.notify_fns.write().push(Arc::new(move |kind, title, text, extra| {
        let Some(core) = app.upgrade() else { return };
        match kind {
            "clear" => door.send(Word::Clear(extra["nids"].as_array().into_iter().flatten().map(|n| st(n).to_string()).collect())),
            _ => {
                let n = Notice::new(kind, title, text, extra, manner::of(&core, kind, extra));
                door.send(Word::Notice(n.fit_for_now(kind)));
            }
        }
        door.send(Word::Turns(turns(&core)));
    }));
}

/// 창에서 쓰고 있는 다른 컴퓨터의 소식도 같은 길로 낸다.
fn hook_far(core: &A, door: Arc<Door>) {
    let app = Arc::downgrade(core);
    watch::listen(core, move |news, gone| {
        let Some(core) = app.upgrade() else { return };
        for n in news {
            door.send(Word::Notice(Notice::far(&core, n)));
        }
        if !gone.is_empty() {
            door.send(Word::Clear(gone));
        }
        door.send(Word::Turns(turns(&core)));
    });
}

/// 사람이 답해야 넘어가는 것의 수. 창에서 쓰고 있는 다른 컴퓨터의 것도 센다.
pub fn turns(core: &A) -> i64 {
    let sql = "SELECT (SELECT COUNT(*) FROM asks WHERE status='pending' AND (expires IS NULL OR expires>?1))
        + (SELECT COUNT(*) FROM msgs WHERE status='waiting' AND (expires IS NULL OR expires>?1))";
    core.store.n(sql, [now()]) + watch::turns(core)
}

/// 알림을 낸다. 윈도우의 알림 일꾼이 아직 없어서(막 로그인했거나 다시 켜지는 중) 못 냈으면 false. 그때는 조금 뒤에 다시 내면 된다.
pub fn show(n: &Notice) -> bool {
    let Err(e) = try_show(n) else { return true };
    plop_core::note!("알림을 내지 못했어요: {e}");
    e.code() != WPN_E_PLATFORM_UNAVAILABLE
}

fn try_show(n: &Notice) -> Result<()> {
    let doc = XmlDocument::new()?;
    doc.LoadXml(&HSTRING::from(n.xml()))?;
    let toast = ToastNotification::CreateToastNotification(&doc)?;
    toast.SetSuppressPopup(!n.manner.pop)?;
    if !n.id.is_empty() {
        toast.SetTag(&HSTRING::from(cut(&n.id, 64)))?;
        toast.SetGroup(&HSTRING::from(GROUP))?;
    }
    let notifier = ToastNotificationManager::CreateToastNotifierWithId(&HSTRING::from(AUMID))?;
    // 꺼 두었으면 Show 는 오류 없이 아무것도 띄우지 않는다. 까닭을 알 수 있게 적는다
    if let Some(off) = notifier.Setting().ok().filter(|s| *s != NotificationSetting::Enabled) {
        plop_core::note!("윈도우 설정에서 알림이 꺼져 있어요({})", off.0);
    }
    notifier.Show(&toast)
}

/// 이미 답했거나 읽은 것은 알림 센터에서도 거둔다.
pub fn clear(ids: &[String]) {
    let Ok(history) = ToastNotificationManager::History() else { return };
    for id in ids {
        // 없는 것을 거두면 오류로 답하는데, 그래도 할 일은 없다
        let _ = history.RemoveGroupedTagWithId(&HSTRING::from(cut(id, 64)), &HSTRING::from(GROUP), &HSTRING::from(AUMID));
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const LOUD: Manner = Manner { pop: true, sound: true };

    fn ask(kind: &str) -> Notice {
        let extra = json!({"id": 12, "kind": kind, "level": 1, "open": "ask:12", "nid": "ask-12"});
        Notice::new("ask", "명령을 실행할까요?", "git push <main>", &extra, LOUD)
    }

    #[test]
    fn an_ask_can_be_answered_from_the_notice() {
        let x = ask("명령").xml();
        assert!(x.contains("arguments=\"allow=12\"") && x.contains("arguments=\"deny=12\"") && x.contains("launch=\"open=ask:12\""));
        assert!(x.contains("git push &lt;main&gt;"));
        XmlDocument::new().unwrap().LoadXml(&HSTRING::from(x)).unwrap();
    }

    #[test]
    fn what_must_be_looked_at_has_no_buttons() {
        assert!(!ask("올리기").xml().contains("<action "));
    }

    #[test]
    fn a_covered_notice_tells_nothing_and_cannot_be_allowed() {
        let x = ask("명령").covered("ask").xml();
        assert!(!x.contains("git push") && !x.contains("명령을") && !x.contains("<action "), "{x}");
        assert!(x.contains("launch=\"open=ask:12\""), "누르면 여전히 그 자리로");
        let n = Notice::new("done", "제주 여행 짜기", "사흘 일정", &json!({"id": 3}), LOUD).covered("done");
        assert!(!n.title.contains("제주") && n.text.is_empty());
    }

    #[test]
    fn plain_words_replace_the_command() {
        let n = Notice::new("ask", "t", "rm -rf /", &json!({"id": 1, "say": "폴더를 지워요"}), LOUD);
        assert_eq!(n.text, "폴더를 지워요");
    }
}
