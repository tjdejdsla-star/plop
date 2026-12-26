//! 여러 일이 함께 도는 때와, 아무 때나 흔들어도 끝맺는지.
use super::super::super::ram::Gate;
use super::super::{book, snap};
use super::*;
use std::collections::BTreeSet;

#[test]
fn two_jobs_are_looked_at_together_only_when_there_is_memory() {
    for (free, together) in [(12.0, true), (1.5, false)] {
        let now: Arc<Mutex<Vec<PathBuf>>> = Arc::default();
        let most: Arc<Mutex<Vec<(usize, usize)>>> = Arc::default();
        let (here, top) = (now.clone(), most.clone());
        let jobs = |all: &[PathBuf]| all.iter().map(|p| p.parent().unwrap().to_path_buf()).collect::<BTreeSet<_>>().len();
        let look = move |t: &mut Turn<'_>| {
            here.lock().push(t.said.cwd.clone());
            if together {
                until(5.0, || jobs(&here.lock()) > 1);
            }
            {
                let all = here.lock();
                top.lock().push((jobs(&all), all.len()));
            }
            std::thread::sleep(Duration::from_millis(100));
            here.lock().retain(|p| *p != t.said.cwd);
            t.judge(Eye::default())
        };
        // 둘 다 만든 뒤에 램이 모자라진다
        let gate = Arc::new(std::sync::Barrier::new(3));
        let wait = gate.clone();
        let make = move |t: &mut Turn<'_>| {
            if t.said.closing() {
                return done(&format!("다 됐어요.{END}"));
            }
            wait.wait();
            wait.wait();
            t.write(if t.said.prompt.contains("첫째") { "two1" } else { "two2" }, "1판");
            done("만들었어요.")
        };
        let s = Stage::with(json!({"ram_gate": true, "ram_check_sec": 3600}), Cast { make: Box::new(make), look: Box::new(look), ..Cast::default() });
        let d = desk(&s.d.app);
        *d.ram.lock() = Gate::seen(12.0, 16.0);
        let ids = [s.add("첫째 화면 만들어 줘", &["보인다"]), s.add("둘째 화면 만들어 줘", &["보인다"])];
        s.d.start();
        gate.wait();
        *d.ram.lock() = Gate::seen(free, 16.0);
        gate.wait();
        ids.iter().for_each(|id| assert_eq!(s.end(*id).s("status"), "done"));
        let most = most.lock();
        assert_eq!((most.len(), most.iter().max()), (4, Some(&if together { (2, most.iter().map(|m| m.1).max().unwrap()) } else { (1, 1) })), "{most:?}");
    }
}

/// 씨앗에서 이어지는 수(0..1). 시험이 늘 같은 길을 걷게.
struct Dice(u64);

impl Dice {
    fn roll(&mut self) -> f64 {
        self.0 ^= self.0 << 13;
        self.0 ^= self.0 >> 7;
        self.0 ^= self.0 << 17;
        (self.0 >> 11) as f64 / (1u64 << 53) as f64
    }

    fn under(&mut self, n: usize) -> usize {
        (self.roll() * n as f64) as usize
    }
}

/// 끊김, 한도, 빈 답, 되풀이. 아무 일도 없으면 None.
fn trouble(t: &mut Turn<'_>, x: f64) -> Option<Outcome> {
    std::thread::sleep(Duration::from_millis((x * 1000.0) as u64 % 10));
    Some(match x {
        x if x < 0.03 => failed(Fail::Down, "socket hang up"),
        x if x < 0.06 => failed(Fail::Other, "panic"),
        x if x < 0.08 => failed(Fail::Limit, "You've hit your limit · resets 11pm"),
        x if x < 0.09 => done(""),
        x if x < 0.10 => {
            (0..6).for_each(|_| t.uses("Bash", json!({"command": "make"})));
            if t.said.stop.is() {
                failed(Fail::Stopped, "")
            } else {
                done("해 볼게요")
            }
        }
        _ => return None,
    })
}

fn names(text: &str) -> BTreeSet<String> {
    text.split_whitespace().map(String::from).collect()
}

/// 지어낸 일 하나. 파일에는 지금 되는 기준의 이름이 적혀 있어, 무엇이 정말 되는지 시험은 안다. blind 는 잘못 볼 확률.
fn shaky(seed: u64, file: &'static str) -> (Cast, f64, usize) {
    let mut d = Dice(seed * 7919 + 1);
    let (count, luck, blind) = (1 + d.under(4), [0.25, 0.6, 0.9][d.under(3)], [0.0, 0.05, 0.15][d.under(3)]);
    let dice = Arc::new(Mutex::new(d));
    let (a, b) = (dice.clone(), dice);
    let make = move |t: &mut Turn<'_>| {
        let roll = || a.lock().roll();
        if t.said.closing() {
            if roll() < 0.1 {
                t.write(file, "답만 쓰라 했는데 고침");
            }
            return trouble(t, roll()).unwrap_or_else(|| done(&format!("다 됐어요.{END}")));
        }
        if roll() < 0.05 {
            t.write(file, "쓰다 만 것");
        }
        if let Some(out) = trouble(t, roll()) {
            return out;
        }
        let have: BTreeSet<String> = names(&read(file)).into_iter().filter(|_| roll() >= 0.08).collect();
        let want = t.said.prompt.lines().filter_map(|l| l.split_once(". ")?.1.split(' ').next().filter(|w| w.starts_with("기준"))).map(String::from);
        let got: BTreeSet<String> = want.filter(|_| roll() < luck).chain(have).collect();
        t.write(file, &got.into_iter().collect::<Vec<_>>().join(" "));
        done(&format!("했어요 {}", t.said.n))
    };
    let look = move |t: &mut Turn<'_>| {
        let roll = || b.lock().roll();
        if let Some(out) = trouble(t, roll()) {
            return out;
        }
        let have = names(&read(file));
        let crits = t.said.crits();
        let works = |text: &str| !text.starts_with("기준") || have.contains(text.split(' ').next().unwrap());
        let bad: Vec<(usize, &str)> = crits.iter().filter(|(_, c)| works(c) == (roll() < blind)).map(|(n, _)| (*n, "해 보니 안 돼요")).collect();
        let unsure: Vec<usize> = crits.keys().filter(|_| roll() < 0.02).copied().collect();
        let better: &[&str] = if roll() < 0.1 { &["더 크게"] } else { &[] };
        t.judge(Eye { bad: &bad, unsure: &unsure, better, ..Eye::default() })
    };
    let more = |_: &mut Turn<'_>| found(&["기준7 이 된다"], None);
    (Cast { make: Box::new(make), look: Box::new(look), more: Box::new(more), ..Cast::default() }, blind, count)
}

/// 마구 멈추고, 이어 하고, 말을 바꾸고, 껐다 켠다. (끝, 어긋난 것, 다시 끝낼 말씀과 누름의 수)
fn shake(seed: u64) -> (String, Vec<String>) {
    let file: &'static str = Box::leak(format!("shake{seed}").into_boxed_str());
    let (cast, blind, count) = shaky(seed, file);
    let mut s = Stage::new(cast);
    let checks: Vec<String> = (0..count).map(|k| format!("기준{k} 이 된다")).collect();
    let id = s.add("장바구니 만들어 줘", &checks.iter().map(String::as_str).collect::<Vec<_>>());
    s.d.start();
    let (mut bad, mut dice, mut said, mut pressed) = (vec![], Dice(seed * 104_729 + 3), 0, 0);
    let end = Instant::now() + Duration::from_secs(40);
    while Instant::now() < end && ["queued", "running"].contains(&s.d.status(id).as_str()) {
        std::thread::sleep(Duration::from_millis(10 + dice.under(100) as u64));
        let x = dice.roll();
        if x < 0.06 && s.post(id, "pause", json!({})).0 == 200 {
            until(10.0, || !running(&s.d.app).contains(&id));
            let j = s.job(id);
            if j.s("status") == "queued" && !crate::work::hold::yours(&j) {
                bad.push(format!("멈춘 일이 저절로 움직임 {}", j.s("hold")));
            }
        } else if (0.06..0.10).contains(&x) && said < 2 {
            said += i32::from(s.post(id, "change", json!({"text": format!("기준{} 도 되게 해 줘", 5 + said)})).0 == 200);
        } else if (0.10..0.12).contains(&x) {
            s.post(id, "finish", json!({"act": "enough"}));
        } else if (0.12..0.18).contains(&x) {
            s = s.reboot();
            s.d.start();
        }
        let j = s.job(id);
        if !running(&s.d.app).contains(&id) && Hold::of(&j).is_some() {
            crate::engines::wake(&s.d.app, None);
            if crate::work::hold::yours(&j) {
                pressed += 1;
                s.post(id, "resume", json!({}));
            } else {
                s.free(id);
            }
        }
        if x > 0.7 {
            crate::engines::wake(&s.d.app, None);
            desk(&s.d.app).ring();
        }
    }
    until(10.0, || !running(&s.d.app).contains(&id));
    let j = s.job(id);
    if j.s("status") != "done" {
        bad.push(format!("끝맺지 못함: {} {} {} {:?}", j.s("status"), j.s("error"), j.s("hold"), s.did(id)));
        return (j.s("status").into(), bad);
    }
    let (card, now) = (s.card(id), read(file));
    let rows = card["rows"].as_array().unwrap();
    let live = book::kept(&s.d.app, id).unwrap();
    let live = live.lock();
    if !live.now().unwrap().snap.same(&snap::take(&s.d.app, id, "")) {
        bad.push(format!("파일이 확인한 판과 다름: {now}"));
    }
    if card["state"] == "done" && rows.iter().any(|r| r["mark"] != "pass" || r["how"] == "") {
        bad.push(format!("통과하지 않은 기준이 있는데 끝: {card}"));
    }
    let want: BTreeSet<String> = rows.iter().filter_map(|r| st(&r["text"]).split(' ').next()).filter(|t| t.starts_with("기준")).map(String::from).collect();
    if card["state"] == "done" && blind == 0.0 && !want.is_subset(&names(&now)) {
        bad.push(format!("안 된 것이 있는데 끝: {now} / {want:?}"));
    }
    if !j.s("result_text").contains("요약:") {
        bad.push("끝맺는 줄이 없음".into());
    }
    let calls = s.said.lock().len();
    if calls > 70 * (1 + said as usize + pressed) {
        bad.push(format!("AI 를 {calls}번 부름"));
    }
    (st(&card["state"]).into(), bad)
}

/// 아무 때나 끊기고, 멈추고, 꺼지고, 말씀이 바뀌어도 끝맺는다. FINISH_SHAKE=번수, FINISH_SEED=첫 씨앗 으로 더 오래 흔들어 볼 수 있다.
#[test]
fn shaken_at_any_moment_it_still_comes_to_a_true_end() {
    let of = |name: &str, or: u64| std::env::var(name).ok().and_then(|v| v.parse().ok()).unwrap_or(or);
    let first = of("FINISH_SEED", 1);
    let odd: Vec<String> =
        (first..first + of("FINISH_SHAKE", 6)).flat_map(|seed| shake(seed).1.into_iter().map(move |b| format!("씨앗 {seed}: {b}"))).collect();
    assert!(odd.is_empty(), "{}", odd.join("\n"));
}
