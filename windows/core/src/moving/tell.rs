//! 보고에 적을 말. 무엇을 왜 두고 왔고 사람이 무엇을 다시 해야 하는지 빠뜨리지 않는다.
use super::files::Ledger;
use super::old::Old;
use super::report::{add, Line, Report};
use super::settings::{Settings, Work};
use super::tables::{names, Seen};
use crate::link;
use crate::prelude::*;
use std::path::Path;

/// 표마다의 이름. 읽지 못한 줄이 있으면 이 이름으로 알린다.
const WHAT: [(&str, &str); 24] = [
    ("projects", "프로젝트"),
    ("threads", "스레드"),
    ("jobs", "맡긴 일"),
    ("talk", "대화"),
    ("memos", "메모"),
    ("mine", "내가 할 일"),
    ("sched", "예약"),
    ("msgs", "알림과 메신저의 말"),
    ("thread_items", "스레드에 든 차례"),
    ("trash_projects", "지운 프로젝트"),
    ("trash_memos", "지운 메모"),
    ("entries", "받은 줄"),
    ("asks", "허용 기록"),
    ("runs", "실행 기록"),
    ("done", "끝난 일 기록"),
    ("tool_calls", "도구 기록"),
    ("marks", "AI 별 결과 기록"),
    ("signals", "바깥 소식"),
    ("agents", "바깥 AI"),
    ("today", "오늘 화면"),
    ("feedback", "의견"),
    ("limit_log", "한도 기록"),
    ("capture_receipts", "받은 표시"),
    ("kv", "기억해 둔 값"),
];
/// 늘 세어 보이는 것은 앞의 이만큼
const SHOWN: usize = 8;

impl Report {
    pub fn brought(&mut self, new: &Store, seen: &Seen, files: Vec<Line>, set: &Settings, work: &Work) {
        let list = &mut self.brought;
        for (table, what) in WHAT.into_iter().take(SHOWN) {
            let say = match table {
                "threads" if seen.made > 0 => {
                    format!("스레드가 없던 때의 일 {}개에는 스레드를 하나씩 만들었어요. 두 주가 지난 것은 보관함에 있어요.", seen.made)
                }
                "jobs" if seen.stopped() > 0 => {
                    format!("하던 일 {}개는 멈춘 채로 왔어요. 옛 plop 에서 끝났는지 보고, 끝나지 않았으면 스레드에서 다시 시도를 눌러 주세요.", seen.stopped())
                }
                "memos" if seen.reading > 0 => format!("읽거나 다시 보던 메모 {}개는 멈춘 채로 왔어요. 메모를 열어 다시 봐 달라고 해 주세요.", seen.reading),
                _ => String::new(),
            };
            let made = if table == "threads" { seen.made } else { 0 };
            add(list, Line::new(what, seen.n(table) + made, say));
        }
        add(list, Line::new("한 번 허용해 기억한 것", new.get("remembered").as_object().map_or(0, Map::len), ""));
        files.into_iter().for_each(|l| add(list, l));
        add(list, Line::named("설정 칸", set.patch.keys().cloned().collect(), ""));
        let Some(dir) = &work.dir else { return };
        let gone = if work.gone > 0 {
            format!(" {}개는 그 자리에 없어요. 옛 plop 에서도 열리지 않던 것이에요.", work.gone)
        } else {
            String::new()
        };
        add(
            list,
            Line::new(
                "결과 파일",
                work.there,
                format!("옮기지 않고 제자리({})에서 그대로 봐요. 첨부도 같아요. 새것부터 400개까지만 확인했어요.{gone}", dir.display()),
            ),
        );
    }

    pub fn left(&mut self, old: &Old, seen: &Seen, set: &Settings, book: &Ledger) {
        let list = &mut self.left;
        let known = |t: &String| names().any(|n| n == t) || ["kv", "held", "held_batch"].contains(&t.as_str());
        let lost: Vec<String> = old.tables().into_iter().filter(|t| !known(t)).collect();
        add(list, Line::new("답을 기다리던 물음", seen.asks, "옛 plop 의 일이 묻던 것이라 닫았어요. 다시 시도하면 새로 물어요."));
        for (what, names, say) in [
            ("맡아 둔 말", waiting(old), "옛 plop 이 맡아 두었다가 보낼 말이에요. 두 번 보내지 않게 두고 왔어요. 옛 plop 을 끈다면 여기서 다시 보내 주세요."),
            (
                "이어 둔 폰",
                link::adopt::phones(&old.dir),
                "폰은 아직 옛 plop 에 이어져 있어요. 옮기는 것은 따로 골라요. 옛 plop 을 끈 뒤에 하면 다시 짝짓지 않아도 돼요.",
            ),
            ("메신저 봇", set.bots.clone(), "새 plop 에는 아직 메신저 봇이 없어요."),
            ("확장", packs(old), "받은 프로그램이 들어 있어 옮기지 않았어요. 쓰던 것은 새 plop 에서 다시 받아 주세요. 옛것은 bundle 폴더에 그대로 있어요."),
            ("새 plop 에 자리가 없는 기록", lost, "옛 기록에만 있는 표예요."),
            ("설정 칸", set.left.clone(), "새 plop 이 읽지 않는 칸이에요."),
            ("여기서 고친 파일", book.kept.clone(), "새 plop 에서 고친 것이라 옛것으로 덮지 않았어요."),
            ("바로 가기", book.links.clone(), "가리키는 곳이 자료 폴더 밖일 수 있어 따라가지 않았어요."),
        ] {
            add(list, Line::named(what, names, say));
        }
        let rest = "사용량을 잰 기록, 한도와 쉬는 때, 옛 푸시 토큰, 브라우저 로그인, 화면 캐시, 옛 백업. 새 plop 이 다시 만들거나 쓰지 않아요.";
        list.push(Line::new("그 밖", 0, rest));
    }

    pub fn again(&mut self, old: &Old, set: &Settings) {
        let box_file = std::fs::read_to_string(old.dir.join("keybox.json")).map(|s| parse(&s)).unwrap_or_default();
        let keys = box_file.as_object().into_iter().flatten().map(|(k, _)| k.clone()).collect();
        let loose = inside(&old.dir.join("secrets"), false);
        for (what, names, say) in [
            ("키 보관소의 키", keys, "값은 이 컴퓨터의 열쇠고리에 그대로 두고 읽지 않았어요. 새 plop 의 키 보관소에 다시 넣어 주세요."),
            ("키나 다른 계정으로 쓰던 AI", set.keyed.clone(), "그 키를 다시 넣거나 그 계정으로 다시 로그인해야 쓸 수 있어요."),
            ("secrets 폴더의 파일", loose, "키가 든 파일이라 옮기지 않았어요. 아직 쓰는 것이면 키 보관소에 넣어 주세요."),
            ("설정에 적혀 있던 비밀 값", set.secrets.clone(), "비밀로 보여 옮기지 않았어요. 키 보관소에 넣어 주세요."),
        ] {
            add(&mut self.again, Line::named(what, names, say));
        }
    }

    pub fn hurt(&mut self, seen: &Seen, set: &Settings, book: &Ledger) {
        let list = &mut self.hurt;
        for (table, what) in WHAT {
            let lost = seen.count.get(table).map_or(0, |t| t.lost);
            add(list, Line::new(what, lost, "파일이 깨져 읽지 못하고 건너뛰었어요."));
        }
        add(list, Line::named("파일", book.shut.clone(), "열리지 않아 건너뛰었어요. 그 파일을 볼 권한이 있는지 확인해 주세요."));
        if set.broken {
            list.push(Line::new("설정 파일", 0, "config.json 이 깨져 있어 읽지 못했어요. 기본 설정으로 시작해요."));
        }
    }

    pub fn changed_here(&mut self, names: Vec<String>) {
        add(&mut self.left, Line::named("여기서 정한 설정", names, "새 plop 에서 바꿨거나 새 plop 이 읽지 못하는 값이라 두었어요."));
    }

    pub fn steps(&mut self, lost: bool) {
        if lost {
            self.next.push("결과를 둔 작업 폴더를 찾지 못했어요. 그 폴더를 알려 주고 다시 가져와 주세요. 그러지 않으면 지난 결과가 열리지 않아요.".into());
        }
        if self.awake {
            self.next.push("옛 plop 이 아직 켜져 있어요. 여기에는 지금까지 적힌 것만 있어요. 이제부터 새 plop 을 쓰려면 옛 plop 을 꺼 주세요.".into());
        }
        match (self.dry, self.restart) {
            (true, _) => {}
            (_, true) => self.next.push("새 plop 을 껐다가 다시 켜 주세요. 작업 폴더와 설정이 그때 바뀌어요.".into()),
            _ => self.next.push("새 plop 을 켜 주세요.".into()),
        }
    }
}

/// 아직 보내지 않은 말의 첫머리.
fn waiting(old: &Old) -> Vec<String> {
    let mut all = vec![];
    let _ = old.rows("held", |r| {
        all.extend((r.s("state") == "wait").then(|| head(&one_line(r.s("text")), 40)));
        Ok(())
    });
    all
}

/// 폴더 안의 이름. 숨긴 것은 뺀다.
fn inside(dir: &Path, folders: bool) -> Vec<String> {
    let name = |e: std::fs::DirEntry| e.file_type().ok().filter(|t| t.is_dir() == folders).and_then(|_| e.file_name().into_string().ok());
    let mut all: Vec<String> = std::fs::read_dir(dir).into_iter().flatten().flatten().filter_map(name).filter(|n| !n.starts_with('.')).collect();
    all.sort();
    all
}

/// 받아 둔 확장 묶음과 내가 만든 스킬.
fn packs(old: &Old) -> Vec<String> {
    let bundle = old.dir.join("bundle");
    let got = inside(&bundle, true).into_iter().filter(|n| n != "mine");
    got.chain(inside(&bundle.join("mine").join("skills"), true)).collect()
}
