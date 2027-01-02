//! 램이 모자라면 새 일을 천천히 시작한다(server/ramgate.py). 도는 일은 건드리지 않는다.
use crate::util::*;
use serde_json::{json, Value};

const GB: f64 = (1u64 << 30) as f64;
/// 막 시작한 일 하나와 확인하는 AI 하나가 곧 쓸 램(GB), 아직 덜 잡았다고 볼 시간(초)
const EACH: f64 = 1.5;
const LOOK: f64 = 0.5;
const SETTLE: f64 = 60.0;

#[derive(Clone, Copy, PartialEq, Eq, Debug, Default)]
pub enum Level {
    #[default]
    Ok,
    /// 모자라다: 한 번에 하나씩
    Warn,
    /// 거의 없다: 새 일은 기다린다
    Crit,
}

#[derive(Default)]
pub struct Gate {
    level: Level,
    /// 남은 램(GB). 막 시작한 일의 몫을 뺀 것
    free: f64,
    /// 모자라기 시작한 때
    since: Option<f64>,
    /// 마지막으로 잰 때와 그 값(남은 것, 전체)
    read: Option<(f64, Option<(u64, u64)>)>,
    /// 막 시작한 일(번호, 시작한 때, 곧 쓸 램)
    starts: Vec<(i64, f64, f64)>,
    /// 램 때문에 아무 일도 못 돌기 시작한 때
    stuck: Option<f64>,
}

impl Gate {
    /// 남은 램이 이만큼이라고 잰 것으로.
    #[cfg(test)]
    pub fn seen(free: f64, total: f64) -> Gate {
        Gate { read: Some((now(), Some(((free * GB) as u64, (total * GB) as u64)))), ..Gate::default() }
    }

    /// 램을 보고 판정한다. 잰 지 얼마 안 됐으면 지난 값을 쓴다.
    pub fn look(&mut self, cfg: &Value, at: f64, mem: impl FnOnce() -> Option<(u64, u64)>) -> Level {
        let gap = num(&cfg["ram_check_sec"]).max(1.0);
        let fresh = self.read.filter(|(t, _)| (0.0..gap).contains(&(at - t)));
        let (_, got) = fresh.unwrap_or_else(|| (at, mem()));
        self.read = Some(fresh.unwrap_or((at, got)));
        self.starts.retain(|(_, t, _)| at - t < SETTLE);
        let off = cfg["ram_gate"] == false;
        self.level = match got.filter(|_| !off) {
            None => Level::Ok, // 재지 못하면 막지 않는다
            Some((free, total)) => {
                self.free = free as f64 / GB - self.starts.iter().map(|s| s.2).sum::<f64>();
                judge(self.free, total as f64 / GB, num(&cfg["ram_need_gb"]))
            }
        };
        self.since = match self.level {
            Level::Ok => None,
            _ => self.since.or(Some(at)),
        };
        self.level
    }

    pub fn started(&mut self, jid: i64, at: f64) {
        self.starts.push((jid, at, EACH));
        self.stuck = None;
    }

    /// 이 일의 결과를 확인할 AI 하나를 더 부른다.
    pub fn looks(&mut self, jid: i64, at: f64) {
        self.starts.push((jid, at, LOOK));
    }

    /// 확인하던 AI 들이 끝났다.
    pub fn looked(&mut self, jid: i64) {
        self.starts.retain(|(j, _, gb)| *j != jid || *gb != LOOK);
    }

    /// 끝난 일은 더 쓸 램이 없다. 짧은 일을 잇달아 맡겨도 줄이 서지 않게 그 몫을 바로 돌려받는다.
    pub fn ended(&mut self, jid: i64) {
        self.starts.retain(|(j, ..)| *j != jid);
    }

    /// 지금 동시에 돌려도 되는 수. 아무것도 안 도는 채 오래 기다렸으면 하나는 시작한다(영영 멈추지 않게).
    pub fn seats(&mut self, limit: usize, busy: bool, cfg: &Value, at: f64) -> usize {
        match self.level {
            Level::Ok => {
                self.stuck = None;
                limit
            }
            Level::Warn => limit.min(1),
            Level::Crit if busy => {
                self.stuck = None;
                0
            }
            Level::Crit => {
                let since = *self.stuck.get_or_insert(at);
                (at - since >= num(&cfg["ram_max_wait_min"]).max(1.0) * 60.0) as usize
            }
        }
    }

    /// 기다리는 일이 없으면 기다린 시간을 잊는다.
    pub fn idle(&mut self) {
        self.stuck = None;
    }

    /// 화면에 보일 줄. 넉넉하면 없다.
    pub fn public(&self) -> Option<Value> {
        let (state, text) = match self.level {
            Level::Ok => return None,
            Level::Warn => ("warn", "메모리가 부족해 새 일을 한 번에 하나씩만 시작해요"),
            Level::Crit => ("crit", "램이 거의 없어 새 일은 잠시 기다리게 하고 있어요"),
        };
        let free = self.free.max(0.0);
        let mut out = json!({"state": state, "text": format!("{text} (남은 램 {free:.1}GB)."), "avail_gb": (free * 10.0).round() / 10.0});
        if let Some(t) = self.since {
            out["since"] = json!(hm(t));
        }
        Some(out)
    }
}

/// need 를 정하지 않으면 전체 램의 1/8(위로는 4GB), 위험은 1/16(위로는 1.5GB).
fn judge(free: f64, total: f64, need: f64) -> Level {
    let need = if need > 0.0 { need } else { (total / 8.0).min(4.0) };
    let crit = (total / 16.0).min(1.5).min(need);
    if free < crit {
        Level::Crit
    } else if free < need {
        Level::Warn
    } else {
        Level::Ok
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn gb(n: f64) -> u64 {
        (n * GB) as u64
    }

    #[test]
    fn little_memory_means_one_at_a_time() {
        let cfg = json!({"ram_check_sec": 10, "ram_max_wait_min": 30});
        let mut g = Gate::default();
        assert_eq!(g.look(&cfg, 0.0, || Some((gb(9.0), gb(16.0)))), Level::Ok);
        assert_eq!(g.seats(10, true, &cfg, 0.0), 10);
        assert!(g.public().is_none());
        assert_eq!(g.look(&cfg, 20.0, || Some((gb(1.5), gb(16.0)))), Level::Warn);
        assert_eq!(g.seats(10, true, &cfg, 20.0), 1);
        assert_eq!(g.public().unwrap()["text"], "메모리가 부족해 새 일을 한 번에 하나씩만 시작해요 (남은 램 1.5GB).");
    }

    #[test]
    fn a_fresh_start_counts_against_free_memory() {
        let cfg = json!({"ram_check_sec": 10});
        let mut g = Gate::default();
        g.started(1, 0.0);
        g.started(2, 0.0);
        assert_eq!(g.look(&cfg, 1.0, || Some((gb(4.0), gb(16.0)))), Level::Warn);
        assert_eq!(g.look(&cfg, 80.0, || Some((gb(4.0), gb(16.0)))), Level::Ok, "일 분이 지나면 잰 값만 본다");
    }

    #[test]
    fn a_finished_job_no_longer_counts_against_free_memory() {
        let cfg = json!({"ram_check_sec": 10});
        let mut g = Gate::default();
        for jid in 1..=9 {
            g.started(jid, jid as f64);
            g.ended(jid);
        }
        g.started(10, 10.0);
        assert_eq!(g.look(&cfg, 11.0, || Some((gb(13.0), gb(16.0)))), Level::Ok);
    }

    #[test]
    fn waiting_long_enough_lets_one_through() {
        let cfg = json!({"ram_check_sec": 10, "ram_max_wait_min": 30});
        let mut g = Gate::default();
        assert_eq!(g.look(&cfg, 100.0, || Some((gb(0.2), gb(16.0)))), Level::Crit);
        assert_eq!(g.seats(10, false, &cfg, 100.0), 0);
        assert_eq!(g.seats(10, false, &cfg, 100.0 + 1800.0), 1);
        assert_eq!(g.seats(10, true, &cfg, 100.0 + 1900.0), 0);
    }

    #[test]
    fn the_gate_can_be_turned_off() {
        let mut g = Gate::default();
        assert_eq!(g.look(&json!({"ram_gate": false}), 0.0, || Some((0, gb(16.0)))), Level::Ok);
    }
}
