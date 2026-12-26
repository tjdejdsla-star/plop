//! 같은 사람의 기기를 QR 없이 잇는 말. 앱이 그 사람의 계정에만 있는 자리(iCloud 키체인)에 넣어 그 사람의 폰에만 건넨다.
//! 본체는 누구의 계정인지 모른다. 건넬 자리가 있는 앱이 달라고 할 때 만들고, 사람이 기기를 끊으면 함께 거둔다(끊은 폰이 곧바로 되살아나지 않게).
use super::home::Home;
use super::{noise, pair, relay, Link};
use crate::prelude::*;
use std::sync::Arc;

/// 폰이 하나도 없이 이만큼 지나면 거둔다. 올 폰을 기다리는 동안에는 중계에 붙어 있어서다.
const LONGEST: f64 = 30.0 * 86400.0;

pub struct Word {
    word: String,
    since: f64,
}

/// 켜 두었나. 아무도 정하지 않았으면 None.
pub fn chosen() -> Option<bool> {
    conf::get()["link"]["family"].as_bool()
}

fn seat(home: &Home) -> String {
    format!("{}/family", home.secret)
}

impl Word {
    fn new() -> Word {
        Word { word: noise::b64(&noise::random::<32>()), since: now() }
    }

    pub fn load(home: &Home) -> Option<Word> {
        let kept: Value = serde_json::from_slice(&crate::os::secret_get(&seat(home)).filter(|_| chosen() == Some(true))?).ok()?;
        let word = kept["word"].as_str().filter(|w| noise::raw32(w).is_some())?;
        Some(Word { word: word.into(), since: kept["since"].as_f64()? })
    }

    fn save(&self, home: &Home) -> Result<(), String> {
        crate::os::secret_set(&seat(home), json!({"word": self.word, "since": self.since}).to_string().as_bytes())
    }

    pub fn fits(&self, word: &str) -> bool {
        noise::same(self.word.as_bytes(), word.as_bytes())
    }
}

impl Link {
    /// 앱에 줄 말과 그것을 놓을 자리의 이름(방). 꺼 두었으면 말이 비어 있다. 처음이면 켜고, on 이 있으면 사람이 고른 대로 한다.
    pub fn family(self: &Arc<Self>, app: &A, on: Option<bool>) -> Result<Value, String> {
        if self.is_copy(self.home()) || !on.or(chosen()).unwrap_or(true) {
            if on == Some(false) {
                self.close_family(app)?;
            }
            return Ok(json!({"ok": true, "on": false, "room": self.home().room, "code": null}));
        }
        let missing = self.kept().family.lock().is_none();
        if missing {
            let new = Word::new();
            new.save(self.home())?;
            conf::patch("link", json!({"family": true}))?;
            *self.kept().family.lock() = Some(new);
            self.turned(app);
        }
        // 중계로 닿을 수 있으면 주소를 싣지 않는다. 집 안 주소는 자주 바뀌어, 그때마다 건넨 것을 고쳐야 한다
        let near = if relay::may_dial() { vec![] } else { self.hints() };
        let code = self.kept().family.lock().as_ref().map(|w| pair::address(self.home(), &w.word, &relay::address(), &near));
        Ok(json!({"ok": true, "on": true, "room": self.home().room, "code": code}))
    }

    pub fn close_family(self: &Arc<Self>, app: &A) -> Result<(), String> {
        conf::patch("link", json!({"family": false}))?;
        *self.kept().family.lock() = None;
        crate::os::secret_del(&seat(self.home()));
        self.turned(app);
        Ok(())
    }

    /// 기다리던 폰이 오래 오지 않으면 거둔다. 1분마다.
    pub fn family_rest(self: &Arc<Self>, app: &A) {
        let Some(kept) = self.kept.get().filter(|_| !self.paired()) else { return };
        if kept.family.lock().as_ref().is_some_and(|w| now() - w.since > LONGEST) {
            if let Err(e) = self.close_family(app) {
                note!("저절로 잇기를 거두지 못했어요: {e}");
            }
        }
    }

    /// 폰이 스스로 떠났다. 다시 올 때까지 기다리는 날을 새로 센다.
    pub fn family_waits(&self) {
        if let Some(w) = self.kept().family.lock().as_mut() {
            w.since = now();
            if let Err(e) = w.save(self.home()) {
                note!("저절로 잇는 말을 적어 두지 못했어요: {e}");
            }
        }
    }

    #[cfg(test)]
    pub fn family_since(&self, at: f64) {
        self.kept().family.lock().as_mut().unwrap().since = at;
    }
}
