//! 우리 집 가계부: 엑셀과 막대그래프, 여러 번 이어 시킨 일, 사람이 손대야 풀리는 실패, 보관한 줄.
use crate::world::{Task, World, ASTRA, BUDGET, OPUS, SONNET};
use crate::{charts, files};
use plop_core::prelude::*;

pub fn fill(w: &World) {
    old(w);
    subs(w);
    card(w);
    month(w);
    merge(w);
}

/// 표로 여는 엑셀과 막대그래프.
fn month(w: &World) {
    let title = w.t("9월 지출 정리", "September spending");
    let ago = w.on(1, "20:15");
    let t = w.thread(ago, Some(BUDGET), title);
    let id = w.order(
        t,
        Task {
            ago,
            text: w.t(
                "9월 영수증 폴더를 읽어서 갈래별로 얼마 썼는지 엑셀로 만들어 줘. 그래프도 하나",
                "Read the September receipts and make a spreadsheet of spending by category. One chart too",
            ),
            title,
            steps: &[
                w.t("영수증 63장 읽기", "Read 63 receipts"),
                w.t("갈래 나누기", "Sort into categories"),
                w.t("합계 맞추기", "Check the totals"),
                w.t("그래프 그리기", "Draw the chart"),
            ],
            need: "files",
            by: ASTRA,
            ..Task::default()
        },
    );
    let rows = [
        ("먹을거리", "Groceries", 612_400),
        ("외식", "Eating out", 284_000),
        ("집세와 관리비", "Rent and bills", 830_000),
        ("교통", "Transport", 96_500),
        ("아이", "Kids", 175_000),
        ("구독", "Subscriptions", 58_700),
        ("그 밖", "Other", 121_300),
    ];
    let head = [w.t("갈래", "Category"), w.t("쓴 돈", "Spent"), w.t("지난달", "Last month"), w.t("달라진 만큼", "Change")].map(String::from).to_vec();
    let mut table = vec![head];
    for (i, (ko, en, won)) in rows.iter().enumerate() {
        let was = won + [38_000, -52_000, 0, 12_500, -20_000, 9_900, 31_000][i];
        table.push(vec![w.t(ko, en).into(), won.to_string(), was.to_string(), (won - was).to_string()]);
    }
    let sheet = w.draft(&format!("플롭-{id}-{}.xlsx", w.t("9월-지출", "september")), files::xlsx(w.t("9월", "September"), &table));
    let say: Vec<String> = rows.iter().map(|r| won(r.2)).collect();
    let bars: Vec<(&str, f64, &str)> = rows.iter().zip(&say).map(|(r, s)| (w.t(r.0, r.1), f64::from(r.2), s.as_str())).collect();
    let chart = w.draft(&format!("플롭-{id}-{}-설명.svg", w.t("9월-지출", "september")), charts::bars(w.t("9월에 쓴 돈", "Spending in September"), &bars));
    w.done(id, ago - 18.0, ASTRA, &format!("{}{sheet}\n{}{chart}{}", w.t(
        "영수증 63장 가운데 61장을 읽었어요. 두 장은 글씨가 지워져 합계에서 뺐고, 표 맨 아래에 따로 적었어요.\n\n요약: 9월에는 217만 7,900원을 썼어요.\n바뀐 것: 영수증 사진 63장 → 갈래별 표 하나\n근거: 갈래 합계와 전체 합계가 같은지 두 번 더했어요\n파일: ",
        "I could read 61 of the 63 receipts. Two were faded, so they are left out and listed at the bottom.\n\n요약: September came to 2,177,900 won.\n바뀐 것: 63 photos of receipts → One table by category\n근거: Added the totals twice and they match\n파일: ",
    ), w.t("보여 줄 것: ", "보여 줄 것: "), w.t(" | 집세가 가장 크고 외식이 5만 원 줄었어요\n못 한 것: 글씨가 지워진 영수증 두 장은 읽지 못했어요\n다음: 10월도 | 10월 영수증도 같은 표에 붙여 줘", " | Rent is the largest; eating out went up by 52,000\n못 한 것: Two faded receipts could not be read\n다음: October too | Add the October receipts to the same table")));
    w.seen(t, id);
}

fn won(n: i32) -> String {
    let s = n.to_string();
    let cut: Vec<&str> = s.as_bytes().rchunks(3).rev().filter_map(|c| std::str::from_utf8(c).ok()).collect();
    cut.join(",")
}

/// 세 번 이어서 시킨 일. 끝난 것이 셋 쌓였다.
fn subs(w: &World) {
    let title = w.t("구독 요금 줄이기", "Cut subscription costs");
    let ago = w.on(2, "19:00");
    let t = w.thread(ago, Some(BUDGET), title);
    let id = w.order(
        t,
        Task {
            ago,
            text: w.t("매달 나가는 구독을 다 모아서 줄일 것을 찾아 줘", "List every subscription we pay for and find what to cut"),
            title,
            steps: &[w.t("카드 내역에서 찾기", "Look through card bills"), w.t("겹치는 것 보기", "Spot what overlaps")],
            need: "think",
            by: OPUS,
            ..Task::default()
        },
    );
    w.done(id, ago - 8.0, OPUS, w.t(
        "| 구독 | 한 달 값 | 마지막으로 쓴 날 |\n|---|---|---|\n| 영상 보기 | 17,000원 | 어제 |\n| 음악 | 10,900원 | 오늘 |\n| 전자책 | 9,900원 | 두 달 전 |\n| 사진 보관 | 4,400원 | 오늘 |\n| 운동 앱 | 16,500원 | 석 달 전 |\n\n요약: 안 쓰는 구독 둘을 찾았어요. 한 달에 26,400원이에요.\n바뀐 것: 얼마 나가는지 몰랐어요 → 다섯 개, 58,700원으로 정리됐어요\n파일: 없음\n다음: 해지 글 써 주기 | 안 쓰는 둘을 해지하는 글을 써 줘",
        "| Subscription | A month | Last used |\n|---|---|---|\n| Video | 17,000 won | Yesterday |\n| Music | 10,900 won | Today |\n| E-books | 9,900 won | Two months ago |\n| Photo storage | 4,400 won | Today |\n| Workout app | 16,500 won | Three months ago |\n\n요약: Two go unused. That is 26,400 won a month.\n바뀐 것: No idea what goes out → Five items, 58,700 won\n파일: 없음\n다음: Write the cancellation | Write the text to cancel the two we do not use",
    ));
    let rounds = [
        (ago - 40.0, w.t("안 쓰는 둘을 해지하는 글을 써 줘", "Write the text to cancel the two we do not use"), w.t("해지하는 글", "Cancellation text"), w.t(
            "전자책: \"이번 달까지만 쓰고 해지할게요. 남은 기간의 요금은 돌려주지 않으셔도 돼요.\"\n\n운동 앱: \"회원 해지를 부탁드려요. 다음 결제일 전에 처리됐는지 답을 주시면 고맙겠습니다.\"\n\n요약: 두 곳에 보낼 해지 글을 썼어요.\n바뀐 것: 없던 글 → 그대로 붙여 보낼 글 두 개\n파일: 없음",
            "E-books: \"Please cancel at the end of this month. No refund is needed.\"\n\nWorkout app: \"Please cancel my membership and confirm before the next payment.\"\n\n요약: Two cancellation texts are ready.\n바뀐 것: Nothing to send → Two texts to paste\n파일: 없음",
        )),
        (ago - 90.0, w.t("둘 다 해지했어. 이제 한 달에 얼마 나가?", "Both are cancelled. What do we pay a month now?"), w.t("다시 셈하기", "Add it up again"), w.t(
            "영상 17,000원, 음악 10,900원, 사진 4,400원이 남았어요.\n\n요약: 이제 한 달에 32,300원이에요. 전보다 26,400원 줄었어요.\n바뀐 것: 58,700원 → 32,300원\n파일: 없음",
            "Video 17,000, music 10,900 and photos 4,400 are left.\n\n요약: It is 32,300 won a month now, 26,400 less than before.\n바뀐 것: 58,700 won → 32,300 won\n파일: 없음",
        )),
    ];
    for (at, text, label, end) in rounds {
        w.again(id, at, text, label);
        w.done(id, at - 3.0, SONNET, end);
    }
    w.seen(t, id);
}

/// 사람이 손대야 이어지는 실패.
fn card(w: &World) {
    let title = w.t("카드 내역 가져오기", "Fetch the card statement");
    let t = w.thread(125.0, Some(BUDGET), title);
    let id = w.order(
        t,
        Task {
            ago: 125.0,
            text: w.t("이번 달 카드 내역을 받아서 가계부에 붙여 줘", "Download this month's card statement and add it to the budget"),
            title,
            steps: &[w.t("카드 누리집 열기", "Open the card site"), w.t("내역 받기", "Download the statement"), w.t("가계부에 붙이기", "Add it to the budget")],
            need: "files",
            by: OPUS,
            ..Task::default()
        },
    );
    w.start(id, 124.0, OPUS, 2, 2.0);
    w.note(id, 122.0, w.t("로그인 화면이 떠서 더 가지 못했어요.", "A sign-in page came up, so I stopped there."));
    w.at(121.0);
    w.s().update_job(id, json!({"status": "failed", "error": w.t("카드 누리집에 로그인이 되어 있지 않아 내역을 열지 못했어요.", "The card site said: permission denied. Please log in there again."), "finished": now()}));
}

/// 까닭만 적힌 실패. 다시 하면 겹칠 수 있어 단추가 없다.
fn merge(w: &World) {
    let title = w.t("지난달 표와 합치기", "Merge with last month");
    let ago = w.on(1, "21:00");
    let t = w.thread(ago, Some(BUDGET), title);
    let id = w.order(
        t,
        Task {
            ago,
            text: w.t("8월 표와 9월 표를 한 파일로 합쳐 줘", "Put the August and September sheets in one file"),
            title,
            steps: &[w.t("두 표 열기", "Open both"), w.t("한 파일로 쓰기", "Write one file")],
            need: "files",
            by: ASTRA,
            ..Task::default()
        },
    );
    w.start(id, ago - 0.5, ASTRA, 2, 2.0);
    w.at(ago - 5.0);
    w.s().update_job(id, json!({"status": "failed", "error": w.t("8월 표가 다른 프로그램에서 열려 있어 저장하지 못했어요.", "The August sheet is open in another program, so nothing was saved."), "finished": now()}));
}

/// 보관한 줄.
fn old(w: &World) {
    let title = w.t("작년 지출 합치기", "Add up last year");
    let ago = w.on(19, "11:00");
    let t = w.thread(ago, Some(BUDGET), title);
    let id = w.order(
        t,
        Task {
            ago,
            text: w.t("작년 달마다 쓴 돈을 한 줄씩 적어 줘", "Give me one line per month for last year"),
            title,
            steps: &[w.t("열두 달 더하기", "Add up twelve months")],
            need: "files",
            by: SONNET,
            ..Task::default()
        },
    );
    w.done(id, ago - 6.0, SONNET, w.t("작년에는 모두 2,540만 원을 썼고, 12월이 가장 많았어요.\n\n요약: 작년 열두 달을 한 표로 모았어요.\n바뀐 것: 달마다 따로 → 한 줄씩 한 표\n파일: 없음", "Last year came to 25.4 million won, and December was the highest.\n\n요약: Twelve months in one table.\n바뀐 것: A file per month → One line per month\n파일: 없음"));
    w.seen(t, id);
    w.s().x("UPDATE threads SET archived_at=? WHERE id=?", (w.now - 12.0 * 86_400.0, t));
}
