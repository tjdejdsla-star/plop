//! 사람이 적고 고르는 것: 할 일, 나와 프로젝트에 대한 기억, 저장한 부탁, 쓰다 만 글, 찾아 온 제안, 고친 말.
use super::auto::obj;
use crate::world::{Both, World, BUDGET, CLUB, SHOP, TRIP};
use plop_core::prelude::*;
use plop_core::util::{clock, day};
use std::fs::File;
use std::path::PathBuf;
use std::time::{Duration, UNIX_EPOCH};

pub fn fill(w: &World) {
    clock::back();
    todos(w);
    memory(w);
    projects(w);
    saved(w);
    offers(w);
}

/// 할 일: 기한이 지난 것, 오늘까지, 며칠 뒤까지, 기한 없는 것, 끝난 것.
fn todos(w: &World) {
    let s = w.s();
    let date = |d: f64| day(now() + d * 86_400.0);
    let one = |text: Both, due: Option<String>, from: Both, done: bool| {
        let id = s.add_mine(w.name(text), Some(w.name(from)), None, None);
        s.set_cols("mine", id, &obj(json!({"kind": "check", "due": due, "created": now() - 86_400.0})), "");
        if done {
            s.set_mine(id, true);
        }
    };
    one(("밀가루 거래처에 송장 받기", "Get the invoice from the flour supplier"), Some(date(-2.0)), SHOP, false);
    one(("간판 가게에 전화하기", "Call the sign shop"), Some(date(0.0)), SHOP, false);
    one(("모임 장소 예약금 내기", "Pay the deposit for the meeting room"), Some(date(3.0)), CLUB, false);
    one(("가을 옷 꺼내 두기", "Get the autumn clothes out"), None, TRIP, false);
    one(("여권 사진 찍기", "Take a passport photo"), Some(date(-1.0)), TRIP, true);
}

fn memory(w: &World) {
    let s = w.s();
    let sheet = w.t(
        "# 나\n\n## 답하는 말\n- 표보다 짧은 문장으로 먼저 알려 주기\n- 값은 원 단위까지 적기\n\n## 일하는 법\n- 고정: 손님에게 나가는 글은 먼저 보여 주기\n- 사진은 자연광으로 찍은 것만 쓰기\n\n## 나에 대해\n- 새벽 5시에 일어나고 오후 3시에 가게를 닫아요\n- 견과류를 쓰는 빵은 따로 굽기\n",
        "# Me\n\n## 답하는 말\n- Short sentences first, tables after\n- Write amounts to the last won\n\n## 일하는 법\n- 고정: Show me anything that goes to customers first\n- Only photos taken in daylight\n\n## 나에 대해\n- Up at 5 am, the shop closes at 3 pm\n- Breads with nuts are baked separately\n",
    );
    let root = s.dir.join("memory");
    // 고친 때는 파일의 때를 읽는다. 맞춰 둔 시계의 때로 적어야 사진마다 같다
    let page = |file: PathBuf, days: f64, text: &str| {
        write_file(&file, text.as_bytes())?;
        let at = UNIX_EPOCH + Duration::from_secs_f64(w.now - days * 86_400.0);
        File::options().write(true).open(&file)?.set_modified(at)
    };
    let project =
        |name: Both, days: f64, text: &str| page(root.join("프로젝트").join(format!("{}.md", w.name(name))), days, &format!("# {}\n\n{text}", w.name(name)));
    let all = [
        page(root.join("나.md"), 1.0, sheet),
        project(
            SHOP,
            2.0,
            w.t(
                "- 저장소는 bakery-order, 기본 가지는 main\n- 결제는 시험 열쇠로만 해 본다\n- 메뉴 사진은 가로 1200픽셀\n",
                "- The repository is bakery-order, default branch main\n- Payments are only tried with the test key\n- Menu photos are 1200 pixels wide\n",
            ),
        ),
        project(
            CLUB,
            5.0,
            w.t(
                "- 매달 둘째 토요일 오전에 보낸다\n- 인사말은 두 문장을 넘기지 않는다\n",
                "- Sent on the second Saturday morning of each month\n- The greeting is two sentences at most\n",
            ),
        ),
        project(BUDGET, 13.0, w.t("- 식비, 재료비, 구독, 교통으로 나눈다\n", "- Categories: food, ingredients, subscriptions, transport\n")),
    ];
    all.into_iter().collect::<std::io::Result<Vec<()>>>().expect("기억을 적어요");
}

/// 프로젝트의 설명과 규칙, 고정한 것.
fn projects(w: &World) {
    let s = w.s();
    let set = |name: Both, about: Both, body: Both, pinned: bool| {
        s.x(
            "UPDATE projects SET about=?, raw_about=?, body=?, pinned=? WHERE name=?",
            (w.name(about), w.name(about), w.name(body), pinned as i64, w.name(name)),
        );
    };
    set(
        SHOP,
        ("손님이 폰으로 빵을 골라 픽업 시간을 정하는 페이지", "Where customers pick bread and a pickup time on their phones"),
        (
            "- 화면 글은 존댓말로\n- 색은 갈색과 크림색만\n- 올리기 전에 폰 화면으로 확인",
            "- Polite wording on every screen\n- Only brown and cream\n- Check on a phone before publishing",
        ),
        true,
    );
    set(
        TRIP,
        ("바닷가 도시에서 보내는 3박 4일", "Four days in a town by the sea"),
        ("- 하루에 차로 두 시간 넘게 다니지 않기", "- No more than two hours of driving a day"),
        false,
    );
    set(
        CLUB,
        ("매달 한 번 보내는 소식지와 모임 준비", "The monthly newsletter and preparing the meetings"),
        ("- 사진에는 얼굴이 나오지 않게", "- No faces in photos"),
        false,
    );
    set(BUDGET, ("한 달 지출을 나누고 남은 돈을 보는 표", "Sorting the month's spending and seeing what is left"), ("", ""), false);
}

/// 저장한 부탁과, 다른 기기에서 쓰다 만 글.
fn saved(w: &World) {
    for (name, text, project) in [
        (
            w.t("주간 정리", "Weekly summary"),
            w.t("이번 주에 끝난 일을 프로젝트별로 세 줄씩 정리해 줘", "Summarize this week's finished work, three lines per project"),
            "",
        ),
        (
            w.t("새 메뉴 소개 글", "New item text"),
            w.t("새 메뉴 하나를 손님이 읽기 쉽게 두 문장으로 소개해 줘", "Introduce a new item in two sentences customers will enjoy"),
            w.name(SHOP),
        ),
        (
            w.t("책 한 권 요약", "One-book summary"),
            w.t("이 책을 모임에서 이야기할 거리 세 가지로 간추려 줘", "Boil this book down to three things to talk about"),
            w.name(CLUB),
        ),
    ] {
        w.post("/snippets", json!({"name": name, "text": text, "project": project}));
    }
    if let Some(t) = w.s().one("SELECT id FROM threads WHERE title=?", [w.t("결제 전 확인 화면 새로 짜기", "Rebuild the review-before-paying screen")])
    {
        w.s().set(&format!("workbench:draft:{}", t.i("id")), json!({"rev": 3, "text": w.t("확인 화면에 픽업 시간도 크게 보이게 하고", "Make the pickup time large on the review screen and"), "at": now() - 540.0}));
    }
    w.s().add_feedback(w.t("표가 폰에서 너무 넓어요. 세 칸까지만 써 주세요.", "Tables are too wide on the phone. Three columns at most, please."), "app");
}

/// 관심사로 찾아 온 것. 새로 온 것, 담아 둔 것, 관심 없다고 한 것.
fn offers(w: &World) {
    let one = |id: i64, status: &str, days: f64, kind: &str, title: Both, why: Both, source: &str, topic: Both, apply: Both| {
        let at = now() - days * 86_400.0;
        json!({
            "id": id, "at": at, "status": status, "by": "Claude", "title": w.name(title), "why": w.name(why), "url": format!("https://{source}/{id}"), "key": format!("{source}/{id}"),
            "source": source, "kind": kind, "topic": w.name(topic), "apply": w.name(apply), "kept_at": if status == "kept" { json!(at + 3_600.0) } else { Value::Null },
        })
    };
    let items = json!([
        one(
            1,
            "new",
            0.3,
            "글",
            ("비 오는 날 매출을 지키는 작은 가게들", "How small shops keep sales on rainy days"),
            ("주문 페이지에 날씨별 추천을 넣는 방법이 나와요", "Shows how to recommend by weather on an order page"),
            "shops.example.com",
            ("가게 운영", "Running a shop"),
            ("비 오는 날 추천 빵 띄우기", "Suggest a bread on rainy days")
        ),
        one(
            2,
            "new",
            0.3,
            "도구",
            ("무료 글꼴 모음: 손글씨 느낌", "Free fonts with a handwritten feel"),
            ("소식지 표지에 어울려요", "Would suit the newsletter cover"),
            "fonts.example.org",
            ("소식지", "Newsletter"),
            ("표지 제목 글꼴 바꿔 보기", "Try a new cover font")
        ),
        one(
            3,
            "new",
            1.2,
            "영상",
            ("반죽 온도 1도의 차이", "What one degree does to dough"),
            ("요즘 오븐 예열표를 만들고 있어서요", "You are making an oven table"),
            "video.example.com",
            ("제빵", "Baking"),
            ("", "")
        ),
        one(
            4,
            "kept",
            3.0,
            "자료",
            ("바닷가 등대 스탬프 지도", "A stamp map of seaside lighthouses"),
            ("여행 일정의 셋째 날에 닿아요", "Touches day three of the trip"),
            "travel.example.org",
            ("여행", "Travel"),
            ("일정에 등대 하나 더하기", "Add one lighthouse to the plan")
        ),
        one(
            5,
            "hidden",
            4.0,
            "소식",
            ("올해의 베스트셀러 100", "This year's top 100 books"),
            ("모임 책을 고를 때 보세요", "For choosing the next book"),
            "books.example.com",
            ("책", "Books"),
            ("", "")
        ),
    ]);
    w.s().set("suggest", json!({"items": items, "seen": [], "more": {(w.name(("제빵", "Baking"))): 2}, "less": {(w.name(("책", "Books"))): 1}, "next_id": 6}));
}
