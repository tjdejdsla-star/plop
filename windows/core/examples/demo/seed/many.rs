//! `--many`: 긴 목록에서도 화면이 버티는지 보게, 스레드 300개와 긴 대화·메모·예약을 더한다.
use crate::world::{Task, World, BUDGET, CARBON, CLUB, NEON, OPUS, SHOP, SONNET, TRIP};
use plop_core::prelude::*;

const THREADS: i64 = 300;
const THINGS: [(&str, &str); 12] = [
    ("크루아상 소개 글", "Croissant description"),
    ("픽업 안내 문자", "Pickup text message"),
    ("9월 영수증", "September receipts"),
    ("등대 가는 길", "Way to the lighthouse"),
    ("모임 사진", "Meeting photos"),
    ("반죽 온도표", "Dough temperature table"),
    ("주문 버튼 글", "Order button wording"),
    ("책 소개 두 줄", "Two-line book blurb"),
    ("숙소 후기", "Places to stay reviews"),
    ("구독 목록", "Subscription list"),
    ("쉬는 날 공지", "Day-off notice"),
    ("새 봉투 도안", "New paper bag drawing"),
];
const ACTS: [(&str, &str); 8] = [
    ("다듬기", "polish"),
    ("표로 만들기", "as a table"),
    ("한 번 더 확인하기", "check again"),
    ("영어로 옮기기", "in English"),
    ("짧게 줄이기", "shorten"),
    ("지난 것과 견주기", "compare with last time"),
    ("사진 고르기", "pick photos"),
    ("틀린 곳 찾기", "find mistakes"),
];

pub fn fill(w: &World) {
    for n in 0..THREADS {
        thread(w, n);
    }
    talk(w);
    memos(w);
    for n in 0..30 {
        let (thing, hour) = (w.name(THINGS[n % THINGS.len()]), 7 + n % 12);
        w.post(
            "/schedule",
            json!({"text": format!("{thing} {}", w.t("새로 온 것이 있는지 확인해 줘", "anything new?")), "when": format!("매일 {hour}시 {}분", n * 7 % 60)}),
        );
    }
    clock::back();
}

/// 앞의 것일수록 요즘 것이다. 다섯에 하나는 프로젝트가 없고, 열에 하나는 두 번째 부탁까지 이어진다.
fn thread(w: &World, n: i64) {
    let ago = 1500.0 + (n * n) as f64 * 1.4 + (n * 37 % 60) as f64;
    let i = n as usize;
    let title = format!("{} {}", w.name(THINGS[i % THINGS.len()]), w.name(ACTS[(i / THINGS.len() + i) % ACTS.len()]));
    let project = [Some(SHOP), Some(TRIP), Some(CLUB), Some(BUDGET), None][i % 5];
    let by = [OPUS, SONNET, NEON, CARBON][i % 4];
    let t = w.thread(ago, project, &title);
    let steps = [w.t("지금 것 읽기", "Read what is there"), w.t("고치기", "Change it"), w.t("다시 읽기", "Read it again")];
    let job = w.order(t, Task { ago, text: &title, title: &title, steps: &steps, by, ..Task::default() });
    w.start(job, ago - 0.5, by, 1, 1.0);
    w.done(
        job,
        ago - 6.0,
        by,
        w.t(
            "결론: 부탁한 대로 고쳤어요.\n바꾼 곳은 세 군데이고, 뜻은 그대로예요.",
            "결론: Done as you asked.\nThree places changed, and the meaning is the same.",
        ),
    );
    w.seen(t, job);
    if n % 10 == 3 {
        w.me(ago - 9.0, Some(t), w.t("고마워", "Thanks"));
    }
    if n % 9 == 4 {
        w.s().x("UPDATE threads SET archived_at=? WHERE id=?", (w.now - (ago - 20.0) * 60.0, t));
    }
}

/// 홈 대화 예순 번과, 한 스레드에서 길게 이어진 대화.
fn talk(w: &World) {
    let long = w.thread(4000.0, Some(CLUB), w.t("다음 모임 책 고르기", "Choosing the next book"));
    for n in 0..60i64 {
        let ago = 4000.0 + n as f64 * 95.0;
        let more = w.t("이 책도 후보에 넣자", "Add this one to the list");
        w.me(ago - 3.0, Some(long), &format!("{}. {more}", 60 - n));
        w.plop(
            ago - 3.4,
            Some(long),
            w.t(
                "넣었어요. 지금 후보는 모두 짧은 소설이라, 산문도 하나 있으면 고르기 좋겠어요.",
                "Added. They are all short novels so far, so one essay would make a better mix.",
            ),
            Value::Null,
        );
        let thing = w.name(THINGS[(n * 5) as usize % THINGS.len()]);
        w.me(ago, None, &format!("{thing} {}", w.t("어디까지 했지?", "- how far did we get?")));
        w.plop(
            ago - 0.4,
            None,
            &format!(
                "{thing}: {}",
                w.t(
                    "지난주에 끝났고, 결과는 스레드에 있어요. 더 고칠 것이 있으면 말해 주세요.",
                    "finished last week, and the result is in its thread. Tell me if anything else should change."
                )
            ),
            Value::Null,
        );
    }
}

fn memos(w: &World) {
    let s = w.s();
    for n in 0..80i64 {
        let ago = 3000.0 + n as f64 * 260.0;
        w.at(ago);
        let title = format!("{} {}", w.name(THINGS[n as usize % THINGS.len()]), w.t("떠오른 생각", "idea"));
        let id = s.ins(
            "INSERT INTO memos(url,norm_url,kind,title,source,summary,raw_notes,created,updated,state,origin,body,ponder_n,pondered_at,read_at) VALUES('','','note',?,'',?,?,?,?,'kept','note',?,1,?,?)",
            rusqlite::params![title, title, title, now(), now(), title, now(), now()],
        );
        let think = json!({"gist": title, "line": w.t("나중에 볼 만해요", "Worth a look later"), "where": w.name(SHOP), "step": w.t("한 줄로 적어 두기", "Write it down in one line"), "act": w.t("적어 두기", "Write it down"), "fit": 40 + n % 50, "read": "all", "by": "Claude"});
        s.x("UPDATE memos SET think=? WHERE id=?", (think.to_string(), id));
    }
}
