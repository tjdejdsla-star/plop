//! 새 판을 언제 어떻게 받을지. 화면의 '새 판' 장이 켜고 끈다.
use crate::prelude::*;

const KEY: &str = "selfupdate:prefs";
const MOST_DAYS: i64 = 30;

#[derive(Clone, Copy, PartialEq, Debug)]
pub struct Prefs {
    /// 하루 한 번 새 판이 있는지 본다
    pub check: bool,
    /// 밤에 저절로 올린다. 아니면 묻기만 한다
    pub night: bool,
    /// 미리 보기 판도 받는다
    pub beta: bool,
    /// 나온 지 며칠 지나야 저절로 올리는지
    pub delay: i64,
}

impl Prefs {
    pub fn of(s: &Store) -> Prefs {
        let v = s.get(KEY);
        Prefs {
            check: v["check"] != json!(false),
            night: v["auto"] != "ask",
            beta: v["channel"] == "beta",
            delay: v["delay_days"].as_i64().unwrap_or(2).clamp(0, MOST_DAYS),
        }
    }

    pub fn show(&self) -> Value {
        json!({"check": self.check, "auto": if self.night { "night" } else { "ask" },
            "channel": if self.beta { "beta" } else { "stable" }, "delay_days": self.delay})
    }

    /// 화면이 보낸 칸만 바꾼 것.
    fn with(mut self, d: &Value) -> Result<Prefs, Bad> {
        if let Some(v) = d.get("check") {
            self.check = v.as_bool().ok_or_else(|| Bad::new(400, "check 는 true·false 예요"))?;
        }
        if let Some(v) = d.get("auto") {
            self.night = one_of(v, "night", "ask").ok_or_else(|| Bad::new(400, "auto 는 night·ask 예요"))?;
        }
        if let Some(v) = d.get("channel") {
            self.beta = one_of(v, "beta", "stable").ok_or_else(|| Bad::new(400, "channel 은 stable·beta 예요"))?;
        }
        if let Some(v) = d.get("delay_days") {
            self.delay = v.as_i64().ok_or_else(|| Bad::new(400, "delay_days 는 0~30 이에요"))?.clamp(0, MOST_DAYS);
        }
        Ok(self)
    }

    /// 바꾼 뒤의 것과, 받을 판의 갈래가 바뀌었는지.
    pub fn change(s: &Store, d: &Value) -> Result<bool, Bad> {
        let was = Prefs::of(s);
        let new = was.with(d)?;
        s.set(KEY, new.show());
        Ok(new.beta != was.beta)
    }
}

/// yes 면 true, no 면 false, 다른 말이면 None.
fn one_of(v: &Value, yes: &str, no: &str) -> Option<bool> {
    match v.as_str()? {
        s if s == yes => Some(true),
        s if s == no => Some(false),
        _ => None,
    }
}
