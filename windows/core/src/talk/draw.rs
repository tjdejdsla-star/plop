//! 대화에서 부탁한 그림을 그 자리에서 한 장 그려 답에 붙인다(server/drawing.py).
//! 대화 AI 가 `[보여주기] 그리기: 제목 | 그릴 모습` 을 쓰면(prompts/talk_draw.md) 여기로 온다. 앞 그림을 고칠 때는 끝에 `| 앞 그림` 이 붙는다.
//! 어느 AI 가 답하든 그림은 그릴 줄 아는 AI(Engine::draws)가 그린다. 끄기 `talk_draw: false`.
use super::{doing, marks, route_line, session, shown, Talks, Turn};
use crate::engines::{self, Fail, Role, Stop, E};
use crate::prelude::*;
use crate::prompts;
use crate::threads::find;
use regex::Regex;
use std::path::{Path, PathBuf};
use std::sync::LazyLock;
use std::time::{Duration, Instant};

/// 다시 해 보는 것까지 모두 합쳐 기다리는 때
const LONGEST: Duration = Duration::from_secs(110);
/// 그리는 곳이 잠깐 붐빌 때 쉬었다 다시 해 보는 때
const AGAIN: [Duration; 3] = if cfg!(test) { [Duration::ZERO; 3] } else { [Duration::ZERO, Duration::from_secs(2), Duration::from_secs(6)] };
/// 언제 풀리는지 모르는 한도
const REST: f64 = 900.0;
/// 그림 한도로 쉬는 AI 와 풀리는 때. 그림 한도는 글 한도와 따로이고 미리 볼 길이 없다
const RESTS: &str = "draw_rest";

const SLOW: &str = "그림이 너무 오래 걸려 멈췄어요. 잠시 뒤 다시 부탁해 주세요.";
const CROWDED: &str = "그림 그리는 곳이 지금 붐벼서 그리지 못했어요. 잠시 뒤 다시 부탁해 주세요.";
const REFUSED: &str = "그림 AI가 이 내용은 그리지 않아요. 내용을 바꿔서 요청하면 다시 그릴게요.";
const FAILED: &str = "그림을 그리지 못했어요. 잠시 뒤 다시 부탁해 주세요.";
const NOBODY: &str = "지금은 그림을 그릴 수 없어요. 설정 > AI 연결에서 Gemini 를 확인해 주세요.";
const LOST: &str = "앞에 그린 그림을 찾지 못했어요. 어떤 그림인지 말하면 새로 그릴게요.";
#[cfg(all(test, unix))]
pub(super) const SAID: [&str; 6] = [SLOW, CROWDED, REFUSED, FAILED, NOBODY, LOST];

static LINE: LazyLock<Regex> = LazyLock::new(|| Regex::new(r"^그리기\s*[:：]\s*(.+)$").expect("고정 정규식"));
/// 가벼운 AI 는 "앞 그림" 자리에 그 파일을 적기도 한다
static REDO: LazyLock<Regex> = LazyLock::new(|| Regex::new(r"(?i)^(?:앞\s*그림\W*|.*[/\\].+\.(?:jpe?g|png|webp))$").expect("고정 정규식"));
static BUSY: LazyLock<Regex> = LazyLock::new(|| Regex::new(r"(?i)\b50[0234]\b|no capacity|unavailable|overloaded|deadline exceeded").expect("고정 정규식"));
static REFUSAL: LazyLock<Regex> = LazyLock::new(|| Regex::new(r"(?i)safety|policy|policies|prohibited|blocked|violat|not allowed").expect("고정 정규식"));

/// 그려 달라는 줄 하나.
#[derive(Debug, PartialEq)]
pub(super) struct Wish {
    title: String,
    look: String,
    /// 고칠 앞 그림을 가리킨 말
    redo: Option<String>,
}

pub(super) fn read(line: &str) -> Option<Wish> {
    let line = LINE.captures(line)?;
    let mut parts: Vec<&str> = line[1].split('|').map(str::trim).filter(|p| !p.is_empty()).collect();
    let redo = if parts.len() > 1 { parts.pop_if(|p| REDO.is_match(p)) } else { None };
    let title = parts.first()?;
    let look = if parts.len() > 1 { parts[1..].join(", ") } else { title.to_string() };
    Some(Wish { title: head(title, 60), look, redo: redo.map(String::from) })
}

/// 그림을 그릴 AI. 그림 한도로 쉬는 중이면 Err(풀리는 때), 그릴 AI 가 없으면 Err(None).
fn drawer(app: &A) -> Result<E, Option<f64>> {
    if conf::get()["talk_draw"] == false {
        return Err(None);
    }
    let rests = app.store.get(RESTS);
    let mut back: Option<f64> = None;
    for name in engines::confs().keys() {
        let Some(e) = engines::get(name).filter(|e| e.draws() && e.available() && engines::resting(app, name).is_none()) else { continue };
        match num(&rests[name.as_str()]) {
            until if until > now() => back = Some(back.map_or(until, |b| b.min(until))),
            _ => return Ok(e),
        }
    }
    Err(back)
}

/// 대화 지시문에 붙일 글: 그리는 법, 한도로 쉬면 그 사정, 그릴 AI 가 없으면 빈 글.
pub(super) fn aid(app: &A) -> String {
    match drawer(app) {
        Ok(_) => format!("\n\n{}", prompts::read("talk_draw.md").trim()),
        Err(Some(until)) => format!("\n\n[그림]\n그림을 새로 그리거나 고쳐 달라는 말은 넘기지 말고 이렇게 알린다: {}", used_up(until)),
        Err(None) => String::new(),
    }
}

fn used_up(until: f64) -> String {
    if until - now() < 3600.0 {
        return "그림을 그릴 수 있는 한도를 다 썼어요. 잠시 뒤에 다시 그릴 수 있어요.".into();
    }
    let near = ((until + 1800.0) / 3600.0).floor() * 3600.0;
    format!("그림을 그릴 수 있는 한도를 다 썼어요. {}쯤 다시 그릴 수 있어요.", engines::when_ko(near))
}

/// 한 장을 그려 답에 붙인다 → 보일 답. 못 그렸으면 까닭을 말한다.
pub(super) fn run(app: &A, t: &Turn, wish: &Wish, ans: String, extra: &mut Map<String, Value>) -> String {
    let key = session::key(&t.here);
    let got = drawer(app).map_err(|until| until.map_or(NOBODY.into(), used_up)).and_then(|e| {
        let base = wish.redo.as_ref().map(|said| before(&app.store, t.reply, &key, said).ok_or(LOST)).transpose()?;
        // 그리기 전에 알린다. 한참 걸리는 사이 폰에서 다른 앱을 보면 나중에 온 알림은 놓친다
        route_line::tell(app, t.reply, "talk", &[]);
        let say = if base.is_some() { "그림 고치는 중" } else { "그림 그리는 중" };
        let made = doing::keep(app, t.reply, "photo", say, || paint(app, &e, t.reply, wish, base))?;
        let mut item = keep(&made, &wish.title).and_then(|p| shown::item(&p, &wish.title)).ok_or(FAILED)?;
        item["drawn"] = json!(key);
        Ok::<_, String>(item)
    });
    // "그려 드릴게요."는 그림이 곧바로 보이니 덜어 낸다
    let idle = marks::is_ack(&ans) || got.is_err() && shown::SHOWS.is_match(&ans);
    let ans = if idle { String::new() } else { ans };
    match got {
        Ok(item) => {
            let media = extra.entry("media").or_insert_with(|| json!([]));
            media.as_array_mut().into_iter().for_each(|m| m.push(item.clone()));
            match wish.redo {
                _ if !ans.is_empty() => ans,
                Some(_) => "고쳤어요.".into(),
                None => "그렸어요.".into(),
            }
        }
        Err(why) => format!("{ans}\n\n{why}").trim().into(),
    }
}

/// 그림 한 장 → AI 의 임시 자리에 놓인 파일. 못 그렸으면 사용자에게 할 말.
fn paint(app: &A, e: &E, reply: i64, wish: &Wish, base: Option<PathBuf>) -> Result<PathBuf, String> {
    let look = match base {
        Some(p) => format!("{}\n\n바탕 그림(ImagePaths): {}\n말하지 않은 것은 바탕 그림 그대로 둔다.", wish.look, p.display()),
        None => wish.look.clone(),
    };
    let small = engines::chain(app, Role::Plan, Some(e.name())).into_iter().find(|(o, _)| o.name() == e.name());
    let model = small.map(|(_, m)| m).unwrap_or_default();
    let (end, stop, runs) = (Instant::now() + LONGEST, Stop::default(), &app.of::<Talks>().runs);
    runs.lock().insert(reply, stop.clone());
    let mut got = Err(String::new());
    for wait in AGAIN {
        std::thread::sleep(wait);
        let left = end.saturating_duration_since(Instant::now());
        if left.as_secs() < 15 || stop.is() {
            break;
        }
        got = e.draw(&look, &model, left, &stop);
        if got.as_ref().err().is_none_or(|why| !BUSY.is_match(why) || engines::reset_in(why).is_some()) {
            break;
        }
    }
    runs.lock().remove(&reply);
    got.map_err(|why| match () {
        _ if stop.is() => "멈췄어요.".into(),
        _ if end <= Instant::now() + Duration::from_secs(1) => SLOW.into(),
        _ => excuse(app, e, &why),
    })
}

fn excuse(app: &A, e: &E, why: &str) -> String {
    let reset = engines::reset_in(why);
    match engines::classify(why) {
        _ if reset.is_none() && BUSY.is_match(why) => CROWDED.into(),
        Fail::Limit => {
            let until = now() + reset.unwrap_or(REST);
            let mut rests = app.store.get(RESTS).as_object().cloned().unwrap_or_default();
            rests.insert(e.name().into(), json!(until));
            app.store.set(RESTS, rests);
            used_up(until)
        }
        Fail::Login => engines::login_text(app, e.as_ref()),
        _ if REFUSAL.is_match(why) => REFUSED.into(),
        _ => FAILED.into(),
    }
}

/// AI 의 임시 자리에서 작업실로 옮겨 둔다. 이름만 보고 알아볼 수 있게.
fn keep(made: &Path, title: &str) -> Option<PathBuf> {
    let plain: String = nfc(title).chars().map(|c| if c.is_alphanumeric() || c == '_' { c } else { ' ' }).collect();
    let stem = head(&plain.split_whitespace().collect::<Vec<_>>().join("-"), 30);
    let stem = format!("{}-{}", if stem.is_empty() { "그림" } else { stem.trim_matches('-') }, fmt("%m%d-%H%M", now()));
    let (dir, ext) = (conf::attach_dir().join("그림"), ext(made));
    let name = |n: usize| dir.join(if n == 0 { format!("{stem}.{ext}") } else { format!("{stem}-{n}.{ext}") });
    let to = (0..).map(name).find(|p| !p.exists())?;
    write_file(&to, &std::fs::read(made).ok()?).ok()?;
    Some(to)
}

/// 이 대화에서 plop 이 그린 그림 가운데 said 가 가리킨 파일, 파일을 적지 않았으면 가장 나중 것. AI 가 적은 다른 파일은 내보내지 않는다.
fn before(s: &Store, reply: i64, key: &str, said: &str) -> Option<PathBuf> {
    let name = said.rsplit_once(['/', '\\']).map(|(_, n)| nfc(n).into_owned());
    let rows = s.q("SELECT extra FROM talk WHERE id<? AND role='hub' AND extra LIKE '%\"drawn\"%' ORDER BY id DESC LIMIT 20", [reply]);
    rows.iter().find_map(|r| {
        let extra = r.json("extra");
        let mine = |m: &&Value| m["drawn"] == key && name.as_ref().is_none_or(|n| *n == nfc(st(&m["name"])));
        extra["media"].as_array()?.iter().filter(mine).find_map(|m| find::behind(st(&m["url"])))
    })
}
