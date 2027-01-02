//! 나에 대한 기억의 목록(server/aboutme.py, memsheet.py sync_me).
//! 원본은 사람이 읽고 고치는 나.md 이고, 저장소(kv me)는 번호와 때, 지운 것(7일)을 들고 있는다. 파일이 바뀌어 있으면 읽을 때 받아들인다.
use super::sheet::{self, Line};
use super::words::{clean, close, kind, norm, refuse, same_frame};
use super::Memory;
use crate::prelude::*;
use serde::{Deserialize, Serialize};
use std::collections::HashSet;

const KEY: &str = "me";
const TRASH_KEEP: f64 = 7.0 * 86400.0;
/// 편집기가 파일을 비웠다가 다시 쓰는 사이일 수 있는 시간(초).
const WRITING: f64 = 3.0;

fn no(b: &bool) -> bool {
    !*b
}

/// 기억 하나. 칸 이름은 Mac 판의 자료와 같다.
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub(super) struct Item {
    pub id: i64,
    pub text: String,
    pub kind: String,
    /// said(직접 말함) noticed(대화에서 알아챔) sheet(문서에서 수정)
    pub src: String,
    pub at: f64,
    #[serde(skip_serializing_if = "no")]
    pub pin: bool,
    /// AI 에게 마지막으로 건넨 때
    #[serde(skip_serializing_if = "Option::is_none")]
    pub last: Option<f64>,
    // 아래는 지운 것에만: 언제, 왜(forget replace tidy), 함께 지운 묶음
    #[serde(skip_serializing_if = "Option::is_none")]
    pub gone: Option<f64>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub by: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub batch: Option<f64>,
}

/// 적을지 물어 둔 말.
#[derive(Clone, Debug, Default, Serialize, Deserialize)]
#[serde(default)]
pub(super) struct Maybe {
    pub id: i64,
    pub text: String,
    pub at: f64,
}

#[derive(Clone, Debug, Default, Serialize, Deserialize)]
#[serde(default)]
pub(super) struct Book {
    pub seq: i64,
    pub items: Vec<Item>,
    pub trash: Vec<Item>,
    pub maybe: Vec<Maybe>,
    /// 마지막으로 맞춰 본 나.md 의 판
    pub sheet: Option<String>,
    /// 나.md 에서 비밀처럼 보여 읽지 않은 줄
    pub sheet_skipped: Vec<Value>,
}

/// 적어 본 결과.
#[derive(Debug, PartialEq)]
pub(super) enum Put {
    Same(Item),
    New(Item),
    /// (새것, 앞의 것)
    Changed(Item, Item),
    No(String),
}

/// 설정의 me: 켜짐, 알아챈 것을 어떻게 할지, 몇 개까지.
pub(super) struct Rules {
    pub on: bool,
    /// auto(바로 적고 알린다) ask(먼저 묻는다) off(직접 말한 것만)
    pub learn: &'static str,
    pub most: usize,
}

pub(super) fn rules() -> Rules {
    let c = conf::get();
    let me = &c["me"];
    let learn = ["ask", "off"].into_iter().find(|l| me["learn"] == **l).unwrap_or("auto");
    let most = Some(int(&me["max"])).filter(|n| *n > 0).unwrap_or(60);
    Rules { on: me["on"] != false, learn, most: most.clamp(5, 200) as usize }
}

/// 지금 기억하는 것.
pub(super) fn read(app: &A) -> Book {
    let mem = app.of::<Memory>();
    let _one = mem.one.lock();
    load(&app.store)
}

/// 읽고 고친다. f 가 (답, 참)을 주면 나.md 와 저장소에 다시 적는다.
pub(super) fn change<T>(app: &A, f: impl FnOnce(&mut Book) -> (T, bool)) -> T {
    let mem = app.of::<Memory>();
    let _one = mem.one.lock();
    let mut b = load(&app.store);
    let (out, save) = f(&mut b);
    if save {
        *mem.hint.lock() = None;
        store(&app.store, &mut b);
    }
    out
}

/// 사람이 고친 한 장을 통째로 받아 고른 모양으로 다시 적는다 → 읽지 않은 줄들. base 가 지금 판과 다르면 None(다른 곳에서 먼저 바뀜).
pub(super) fn replace(app: &A, text: &str, base: Option<&str>) -> Option<Vec<Value>> {
    let mem = app.of::<Memory>();
    let _one = mem.one.lock();
    if sheet::stale(&sheet::me_path(&app.store), base) {
        return None;
    }
    let mut b = load(&app.store);
    let (lines, skipped) = sheet::parse_me(text);
    b.accept(lines, now());
    b.sheet_skipped = skipped.iter().take(10).cloned().collect();
    *mem.hint.lock() = None;
    store(&app.store, &mut b);
    Some(skipped)
}

/// 건넨 날만 적는다. 화면을 깨우지도, 파일을 다시 쓰지도 않는다.
pub(super) fn touch(app: &A, ids: &[i64]) {
    let mem = app.of::<Memory>();
    let _one = mem.one.lock();
    let mut b = load(&app.store);
    let mut hit = false;
    for it in b.items.iter_mut().filter(|i| ids.contains(&i.id) && i.last.is_none_or(|l| day(l) != today())) {
        (it.last, hit) = (Some(now()), true);
    }
    if hit {
        app.store.set(KEY, json!(b));
    }
}

fn store(s: &Store, b: &mut Book) {
    let text = sheet::render_me(&b.items);
    match write_file(&sheet::me_path(s), text.as_bytes()) {
        Ok(()) => b.sheet = Some(sheet::ver(&text)),
        Err(e) => crate::note!("나.md 를 저장하지 못했어요: {e}"),
    }
    s.set(KEY, json!(b));
    s.changed();
}

fn load(s: &Store) -> Book {
    let mut b: Book = serde_json::from_value(s.get(KEY)).unwrap_or_default();
    let t = now();
    b.trash.retain(|i| t - i.gone.unwrap_or(0.0) < TRASH_KEEP);
    let path = sheet::me_path(s);
    let Ok(text) = std::fs::read_to_string(&path) else {
        if !b.items.is_empty() {
            store(s, &mut b); // 파일이 사라졌으면 들고 있던 것으로 다시 만든다
        }
        return b;
    };
    let ver = sheet::ver(&text);
    if b.sheet.as_ref() == Some(&ver) {
        return b;
    }
    let (lines, skipped) = sheet::parse_me(&text);
    let shrunk = b.items.len() >= 4 && lines.len() * 2 < b.items.len();
    if shrunk && sheet::when(&path).is_none_or(|w| t - w < WRITING) {
        return b; // 이번엔 받지 않고 다음에 다시 읽는다
    }
    b.accept(lines, t);
    b.sheet = Some(ver);
    b.sheet_skipped = skipped.into_iter().take(10).collect();
    s.set(KEY, json!(b));
    s.changed();
    b
}

impl Book {
    fn next(&mut self) -> i64 {
        self.seq += 1;
        self.seq
    }

    /// 사람이 고친 한 장을 받아들인다. 같은 줄과 고쳐 쓴 줄은 번호와 때를 잇고, 사라진 줄은 되돌릴 수 있게 치워 둔다.
    fn accept(&mut self, lines: Vec<Line>, t: f64) {
        let first = self.sheet.is_none(); // 한 번도 맞춰 본 적 없으면 파일에 없는 기억도 지우지 않고 합친다
        let mut old = std::mem::take(&mut self.items);
        let mut take = |hit: &dyn Fn(&Item) -> bool| old.iter().position(hit).map(|i| old.remove(i));
        // 그대로인 줄부터 짝지어야 고쳐 쓴 줄이 남의 번호를 가져가지 않는다
        let mut pairs: Vec<(Line, Option<Item>)> = lines
            .into_iter()
            .map(|l| {
                let n = norm(&l.text);
                let same = take(&|i| norm(&i.text) == n);
                (l, same)
            })
            .collect();
        for (l, was) in pairs.iter_mut().filter(|p| p.1.is_none()) {
            let n = norm(&l.text);
            *was = take(&|i| close(&norm(&i.text), &n));
        }
        for (l, was) in pairs {
            let was = was.unwrap_or_else(|| Item { id: self.next(), src: "sheet".into(), at: t, ..Default::default() });
            self.items.push(Item { text: l.text, kind: l.kind, pin: l.pin, ..was });
        }
        if first {
            self.items.append(&mut old);
        } else if !old.is_empty() {
            self.bin(old, "forget");
        }
    }

    /// 치워 둔다. 한꺼번에 치운 것은 한꺼번에 되돌린다.
    fn bin(&mut self, gone: Vec<Item>, by: &str) {
        let (t, batch) = (now(), self.next() as f64);
        self.trash.extend(gone.into_iter().map(|i| Item { gone: Some(t), by: Some(by.into()), batch: Some(batch), ..i }));
    }

    /// 기억 하나를 적는다. at 은 바꿀 기억의 번호.
    pub fn put(&mut self, text: &str, src: &str, at: Option<i64>, most: usize) -> Put {
        let t = clean(text);
        if let Some(why) = refuse(&t) {
            return Put::No(why);
        }
        let n = norm(&t);
        if let Some(it) = self.items.iter_mut().find(|i| norm(&i.text) == n) {
            it.at = now();
            return Put::Same(it.clone());
        }
        let old = self.items.iter().position(|i| Some(i.id) == at).or_else(|| self.items.iter().position(|i| same_frame(&i.text, &t)));
        if src == "noticed" && old.is_some_and(|i| self.items[i].pin) {
            return Put::No("고정한 기억은 직접 바꿔 주세요.".into());
        }
        if old.is_none() && self.items.len() >= most {
            return Put::No(format!("기억은 {most}개까지예요. 설정에서 안 쓰는 것을 지운 뒤 다시 말해 주세요."));
        }
        let mut it = Item { id: self.next(), kind: kind(&t).into(), text: t, src: src.into(), at: now(), ..Default::default() };
        self.maybe.retain(|m| norm(&m.text) != n);
        let Some(old) = old.map(|i| self.items.remove(i)) else {
            self.items.push(it.clone());
            return Put::New(it);
        };
        it.pin = old.pin;
        self.items.push(it.clone());
        self.trash.push(Item { gone: Some(now()), by: Some("replace".into()), ..old.clone() });
        Put::Changed(it, old)
    }

    /// 고른 기억을 치운다 → 치운 것들.
    pub fn forget(&mut self, pick: impl Fn(&Item) -> bool) -> Vec<Item> {
        let (gone, keep): (Vec<Item>, Vec<Item>) = std::mem::take(&mut self.items).into_iter().partition(pick);
        self.items = keep;
        if !gone.is_empty() {
            self.bin(gone.clone(), "forget");
        }
        gone
    }

    /// 마지막에 한꺼번에 치운 것들을 되돌린다. 그사이 같은 말을 다시 적었으면 그것을 둔다.
    pub fn undo(&mut self, by: &str) -> Vec<Item> {
        let last = self.trash.iter().filter(|i| i.by.as_deref() == Some(by)).filter_map(|i| i.batch).reduce(f64::max);
        let Some(last) = last else { return vec![] };
        let (back, rest): (Vec<Item>, Vec<Item>) = std::mem::take(&mut self.trash).into_iter().partition(|i| i.batch == Some(last));
        self.trash = rest;
        let have: HashSet<String> = self.items.iter().map(|i| norm(&i.text)).collect();
        let back: Vec<Item> = back.into_iter().filter(|i| !have.contains(&norm(&i.text))).map(|i| Item { gone: None, by: None, batch: None, ..i }).collect();
        self.items.extend(back.iter().cloned());
        back
    }

    /// 겹치는 줄로 고른 것을 치운다.
    pub fn merge(&mut self, ids: &HashSet<i64>) -> usize {
        let (gone, keep): (Vec<Item>, Vec<Item>) = std::mem::take(&mut self.items).into_iter().partition(|i| ids.contains(&i.id) && !i.pin);
        self.items = keep;
        let n = gone.len();
        if n > 0 {
            self.bin(gone, "tidy");
        }
        n
    }

    /// AI 가 알아챈 말을 적을지 물어 둔다. 이미 아는 말이면 거짓.
    pub fn wonder(&mut self, text: &str) -> bool {
        let n = norm(text);
        if self.items.iter().any(|i| norm(&i.text) == n) || self.maybe.iter().any(|m| norm(&m.text) == n) {
            return false;
        }
        let id = self.next();
        self.maybe.push(Maybe { id, text: text.into(), at: now() });
        let from = self.maybe.len().saturating_sub(5);
        self.maybe.drain(..from);
        true
    }
}
