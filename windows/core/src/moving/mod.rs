//! 옛 plop(server/*.py)에서 옮겨 오기. 그 자료 폴더를 읽기만 하고, 빈 새 자료 폴더에 기록·파일·설정을 채운다.
//!
//!   old       옛 폴더를 찾고, 파일째 베낀 기록을 깨진 자리까지 견디며 읽는다
//!   tables    표마다 한 줄씩. 하던 일은 멈춘 채로, 예약은 꺼 둔 채로     kept  kv 표에서 남길 것
//!   landed    앱에 이미 들어간 일의 보고
//!   codex     Codex 가 고른 모델의 이름
//!   quiet     스스로 도는 것 끄기        settings  config.json 과 작업 폴더   files  기억·내 기능 같은 파일
//!   packs     받아 붙인 꾸러미와 MCP 서버, 내 스킬
//!   pour      다 채운 것을 진짜 기록에 한 번에 붓는다. 그 앞에서 멈추면 새 자료는 그대로다
//!   report    보고의 꼴      tell  가져온 것, 두고 온 것과 까닭
//!
//! 여러 번 해도 된다. 가져온 뒤에 여기서 바뀐 것이 있으면 멈추고 알린다. 폰과 연결 열쇠는 따로 고른다(link::adopt).
//! 옛 plop 을 끄고 그 자리를 이어받을 때(instead)는 스스로 돌던 것을 켜 둔 채로, 폰까지 한 번에 가져온다.
mod codex;
mod files;
mod kept;
mod landed;
mod old;
mod packs;
mod pour;
mod quiet;
mod report;
#[cfg(test)]
mod sample;
mod settings;
mod tables;
mod tell;
#[cfg(test)]
mod tests;

use crate::http::Peer;
use crate::prelude::*;
use crate::{app, link, memo};
use files::{Aside, Ledger};
use old::Old;
use parking_lot::Mutex;
use report::{add, Line, Report};
use std::sync::Arc;

/// 한 번에 하나만 옮긴다.
#[derive(Default)]
struct Busy(Mutex<()>);

/// 무엇을 어떻게 가져올지.
#[derive(Clone, Debug, Default)]
pub struct Ask {
    /// 옛 자료 폴더
    pub from: String,
    /// 보기만 한다
    pub dry: bool,
    /// 결과를 둔 작업 폴더. 설정에 없고 찾지도 못할 때
    pub work: Option<String>,
    /// 새 plop 에 있던 기록을 따로 남겨 두고 바꾼다
    pub over: bool,
    /// 꺼 둔 옛 plop 의 자리를 이어받는다. 예약과 지켜보기, 내 기능이 켜진 채로 오고 폰도 이쪽으로 이어진다
    pub instead: bool,
    /// 켜져 있는 새 plop 의 포트. 명령 창에서 부르면 0. 옛 plop 이 켜져 있는지 볼 때 저를 옛 것으로 보지 않게
    pub port: u16,
}

const STILL_ON: &str = "이전 plop 이 아직 실행 중이에요. 종료하고 다시 해 주세요. 두 plop 이 같은 키로 실행되면 폰이 나중에 연결된 쪽에만 연결돼요.";
const FOLLOWS: &str = "폰에서는 할 일이 없어요. 다시 연결하지 않아도 이 plop 에 연결돼요.";

// ---------------------------------------------------------------- 기록
/// 기록, 파일, 설정을 가져온다. 폰은 자리를 이어받을 때만 함께 옮긴다.
pub fn records(s: &Store, ask: &Ask) -> Result<Report, Bad> {
    let no = |e: String| Bad::new(400, e);
    let old = Old::open(old::find(&ask.from).map_err(no)?).map_err(no)?;
    let awake = old::awake(&old.dir, ask.port);
    if ask.instead && !ask.dry && awake {
        return bad(409, STILL_ON);
    }
    let was = s.get(pour::MARK);
    if ask.port > 0 && !ask.dry {
        pour::quiet(s)?;
    }
    let blocked = pour::used(s, &was).filter(|_| !ask.over);
    if let Some(why) = blocked.as_ref().filter(|_| !ask.dry) {
        return bad(409, why.clone());
    }
    let fresh = old.room().at("new.db");
    let new = Store::open(&fresh, Arc::default()).map_err(|e| no(format!("새 자료 폴더에 저장하지 못했어요: {e}")))?;
    tables::ready(&new);
    let seen = tables::fill(&old, &new, ask.instead).map_err(no)?;
    kept::places(&old, &new).map_err(no)?;
    let mut set = settings::read(&old.dir);
    set.rules(packs::rules(&old));
    let work = set.work(&old, ask.work.as_deref()).map_err(no)?;
    let off = if ask.instead { quiet::bots(&set) } else { quiet::all(&old, &new, &set, &seen) };
    let shelf = (ask.over && !ask.dry).then(|| conf::data().join("backups").join(format!("plop-옮기기앞-{}-{}", fmt("%Y%m%d-%H%M%S", now()), token(4))));
    let aside = Aside::take(shelf.as_deref().filter(|_| was.is_null())).map_err(|e| Bad::new(507, e))?;
    let mut book = Ledger::new(&was["files"], ask.dry);
    let brought = files::bring(&old, &seen, &mut book).map_err(no)?;
    let mut r = Report { ok: true, dry: ask.dry, from: old.dir.to_string_lossy().into_owned(), backup: old.backup, awake, off, ..Report::default() };
    r.until = tables::until(&old);
    r.brought(&new, &seen, brought, &set, &work);
    let phones = if ask.instead { link::adopt::phones(&old.dir) } else { vec![] };
    let moves = !phones.is_empty();
    if moves {
        link::adopt::adopt(&old.dir, &conf::data(), true).map_err(|e| Bad::new(409, e))?;
    }
    add(&mut r.brought, Line::named("연결된 폰", phones, FOLLOWS));
    r.left(&old, &seen, &set, &book, moves);
    r.again(&old, &set);
    r.hurt(&seen, &set, &book);
    if let Some(why) = blocked {
        r.next.push(why.clone());
        r.taken = Some(why);
    } else if !ask.dry {
        let mark = json!({"at": now(), "from": r.from, "files": book.now, "conf": set.patch, "off": r.off});
        pour::into(&fresh, s, mark, shelf.as_deref(), ask.port > 0)?;
        aside.settle();
        r.changed_here(settings::save(set.patch, &was["conf"]));
        if moves {
            link::adopt::adopt(&old.dir, &conf::data(), false).map_err(|e| Bad::new(409, format!("기록은 모두 옮겼는데 폰은 이어받지 못했어요. {e}")))?;
        }
        r.restart = ask.port > 0;
    }
    r.need_work = work.dir.is_none() && work.gone > 0;
    r.steps(r.need_work);
    Ok(r)
}

// ---------------------------------------------------------------- 폰
/// 폰과 연결 열쇠만 넘겨받는다. 옛 plop 이 켜져 있으면 하지 않는다.
pub fn phones(ask: &Ask) -> Result<Report, Bad> {
    let dir = old::find(&ask.from).map_err(|e| Bad::new(400, e))?;
    if !ask.dry && old::awake(&dir, ask.port) {
        return bad(409, STILL_ON);
    }
    let names = link::adopt::adopt(&dir, &conf::data(), ask.dry).map_err(|e| Bad::new(409, e))?;
    let mut r = Report {
        ok: true,
        dry: ask.dry,
        from: dir.to_string_lossy().into_owned(),
        awake: old::awake(&dir, ask.port),
        restart: !ask.dry && ask.port > 0,
        ..Report::default()
    };
    add(&mut r.brought, Line::named("연결된 폰", names, FOLLOWS));
    if ask.dry && r.awake {
        r.next.push("이전 plop 을 종료한 뒤에 가져와 주세요.".into());
    }
    if !ask.dry {
        let start = if r.restart {
            "새 plop 을 껐다가 다시 켜 주세요. 그때부터 폰이 이 plop 으로 이어져요."
        } else {
            "새 plop 을 켜 주세요. 그때부터 폰이 이 plop 으로 이어져요."
        };
        r.next.push(start.into());
    }
    if truthy(&conf::get()["link"]["off"]) {
        r.next.push("폰 연결을 꺼 두었어요. 폰을 쓰려면 config.json 의 link 에서 off 를 지워 주세요.".into());
    }
    r.next.push("이전 plop 이 다시 실행되지 않게 해 주세요. 로그인할 때 자동으로 실행되게 설정했다면 그것도 꺼 주세요. 두 plop 이 같은 키를 쓰면 연결이 충돌해서, 폰이 나중에 연결된 쪽에만 연결돼요.".into());
    Ok(r)
}

// ---------------------------------------------------------------- 화면이 부르는 주소
/// 이 컴퓨터에서 사람이 부를 때만. 맡긴 일은 guard 가 막는다.
fn call(app: &A, rq: &Rq, run: impl FnOnce(&Ask) -> Result<Report, Bad>) -> Res {
    if !matches!(rq.from, Peer::Local(_)) {
        return bad(403, "옮겨 오기는 plop 이 켜진 컴퓨터에서 해 주세요.");
    }
    let busy = app.of::<Busy>();
    let Some(_one) = busy.0.try_lock() else { return bad(409, "지금 옮기는 중이에요. 끝난 뒤에 다시 해 주세요.") };
    let d = rq.json()?;
    let on = |k: &str| d[k] == true;
    let ask = Ask {
        from: st(&d["from"]).into(),
        dry: on("dry"),
        work: d["work"].as_str().map(String::from),
        over: on("over"),
        instead: on("instead"),
        port: app.port(),
    };
    let r = run(&ask)?;
    app.store.changed();
    let mut out = json!(r);
    out["say"] = json!(r.say());
    Ok(out.into())
}

/// 켜져 있는 이 plop 에 가져온다. 읽고 있는 메모는 기록에 표시가 없어 따로 본다.
fn here(app: &A, ask: &Ask) -> Result<Report, Bad> {
    if !ask.dry && memo::busy(app).is_some() {
        return bad(409, "지금 메모를 읽고 있어요. 다 읽은 뒤에 다시 해 주세요.");
    }
    records(&app.store, ask)
}

pub const PIECE: Piece = Piece {
    name: "moving",
    routes: |r| {
        r.post("/internal/moving", |app, rq| call(app, rq, |ask| here(app, ask)));
        r.post("/internal/moving/phones", |app, rq| call(app, rq, phones));
    },
    ..Piece::NONE
};

// ---------------------------------------------------------------- 명령 창
const HOW: &str = "plop-core import <이전 자료 폴더> [--dry-run] [--work <작업 폴더>] [--over] [--instead]\n\
    plop-core import <이전 자료 폴더> --phones [--dry-run]\n\n\
    이전 plop 의 자료 폴더(plop.db 가 든 곳)를 읽기만 하고, 지금 자료 폴더(PLOP_DATA)를 채워요.\n\
    --dry-run  무엇을 가져올지 보기만 해요\n\
    --work     결과를 둔 작업 폴더. 이전 설정에 적혀 있지 않을 때만 필요해요\n\
    --over     지금 자료 폴더에 기록이 있어도 바꿔요. 있던 기록은 backups 에 따로 남겨요\n\
    --instead  꺼 둔 이전 plop 을 대신해요. 예약과 지켜보기, 내 기능이 켜진 채로 옮겨지고 연결된 폰도 함께 옮겨져요\n\
    --phones   연결된 폰과 연결 키만 가져와요. 이전 plop 을 끈 뒤에 하세요";

fn read(args: &[String]) -> Option<(Ask, bool)> {
    let (mut ask, mut phones, mut rest) = (Ask::default(), false, args.iter());
    while let Some(a) = rest.next() {
        match a.as_str() {
            "--dry-run" => ask.dry = true,
            "--over" => ask.over = true,
            "--instead" => ask.instead = true,
            "--phones" => phones = true,
            "--work" => ask.work = Some(rest.next()?.clone()),
            a if a.starts_with("--") || !ask.from.is_empty() => return None,
            a => ask.from = a.into(),
        }
    }
    (!ask.from.is_empty()).then_some((ask, phones))
}

/// `plop-core import …`. 끝 번호를 준다.
pub fn main(args: &[String]) -> i32 {
    let Some((ask, only_phones)) = read(args) else {
        eprintln!("{HOW}");
        return 2;
    };
    let data = conf::data();
    let new = !data.exists();
    let done = run(&ask, only_phones);
    if ask.dry && new {
        let _ = std::fs::remove_dir(&data); // 보기만 했으면 빈 폴더도 남기지 않는다
    }
    match &done {
        Ok(r) => println!("{}", r.say()),
        Err(e) => eprintln!("{}", e.msg),
    }
    i32::from(done.is_err())
}

fn run(ask: &Ask, only_phones: bool) -> Result<Report, Bad> {
    let (data, file) = (conf::data(), conf::data().join("plop.db"));
    std::fs::create_dir_all(&data).map_err(|e| Bad::new(500, format!("새 자료 폴더를 만들지 못했어요: {e}")))?;
    if !ask.dry && app::already_on(&data).is_some() {
        return bad(409, "새 plop 이 켜져 있어요. 끄고 다시 해 주세요.");
    }
    if only_phones {
        return phones(ask);
    }
    // 보기만 할 때는 없는 기록을 만들지 않는다
    let at = if ask.dry && !file.exists() { ":memory:".into() } else { file };
    let s = Store::open(&at, Arc::default()).map_err(|e| Bad::new(500, format!("새 기록을 열지 못했어요: {e}")))?;
    records(&s, ask)
}
