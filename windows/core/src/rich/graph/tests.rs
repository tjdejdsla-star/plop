use super::*;
use crate::rich::block;

fn form(body: &str, want: &str) -> String {
    make(body, want).0.map_or(String::new(), |g| g["form"].as_str().unwrap().into())
}

const WEEK: &str = "월 | 1\n화 | 4\n수 | 7\n목 | 10\n금 | 13\n토 | 16\n일 | 19";

#[test]
fn numbers_are_read_the_way_people_write_them() {
    let read = [
        ("1,200원", 1200.0),
        ("1억 2,000만", 1.2e8),
        ("약 3.5%", 3.5),
        ("−6도", -6.0),
        ("(1,200)", -1200.0),
        ("-$30", -30.0),
        ("1.2K", 1200.0),
        ("2시간 30분", 150.0),
        ("5kg", 5.0),
        ("3천원", 3000.0),
        ("2천만", 2e7),
        ("5 m", 5.0),
        (".5", 0.5),
    ];
    for (s, v) in read {
        assert!((value::number(s).unwrap() - v).abs() < 1e-6 * v.abs(), "{s}");
    }
    let huge = "9".repeat(400);
    for s in ["모름", "", "-", &huge, "1.2.3", "010-1234-5678"] {
        assert_eq!(value::number(s), None, "{s}");
    }
}

#[test]
fn moments_are_read_with_their_kind() {
    use value::{when, Kind};
    let kind = |s| when(s).map(|w| w.0);
    assert_eq!((kind("12월 28일"), kind("2026-01-05"), kind("2월 31일"), kind("2026.13.1")), (Some(Kind::Day), Some(Kind::Date), None, None));
    assert_eq!((when("오후 3시 반"), when("3주차")), (Some((Kind::Clock, 930.0)), Some((Kind::Nth("주".into()), 3.0))));
}

#[test]
fn the_shape_follows_the_values() {
    let list = (0..30).map(|i| (i * 7 % 50).to_string()).collect::<Vec<_>>().join("\n");
    let picks = [
        ("월세 | 만원 | 막대\n강남 | 120\n마포 | 85".to_string(), "bar"),
        (format!("걸음 | 보\n{WEEK}"), "line"),
        (format!("걸음 | 보 | 막대\n{WEEK}"), "bar"),
        ("표 | %\n가 | 60\n나 | 40".into(), "share"),
        ("표 | 원 | 비율\n가 | 60\n나 | -40".into(), "bar"),
        ("표 | 원 | 비율\n가 | 0\n나 | 0".into(), "bar"),
        ("독서 | 권 | 달성\n1월 | 4 | 5".into(), "goal"),
        ("몸무게 | kg | 전후\n나 | 72 | 68".into(), "change"),
        ("몸무게 | kg | 전후\n가 | 72\n나 | 68".into(), "bar"),
        ("가 | 2026-01-03 | 1월 5일\n나 | 1월 6일 | 1월 8일".into(), "time"),
        (list.clone(), "hist"),
        ("값 | 원 | 분포\n1,200, 3,400, 2,100, 900, 5,000, 1,900".into(), "hist"),
        ("사이트 | | 선 | 방문자(명) | 전환(%)\n1월 | 12000 | 2\n2월 | 14000 | 3\n3월 | 9000 | 2".into(), "multi"),
        ("표 | | | a | b | c | d | e\n가 | 1 | 2 | 3 | 4 | 5\n나 | 1 | 2 | 3 | 4 | 5".into(), "grid"),
        ("표 | 원 | 레이더\n가 | 1\n나 | 2".into(), "bar"),
        ("제목 | 원 | 막대\n가 | 모름".into(), ""),
        ("제목 | 원 | 막대\n가 | 3".into(), ""),
        (String::new(), ""),
        ("|||\n---\n||".into(), ""),
    ];
    for (body, want) in picks {
        assert_eq!(form(&body, ""), want, "{body}");
    }
    assert_eq!(form("가 | 3\n나 | 5\n다 | 1", "비율"), "share");
}

#[test]
fn values_said_on_the_picture_are_the_values_given() {
    let texts = |body: &str| {
        make(body, "").0.unwrap()["rows"].as_array().unwrap().iter().map(|r| r["lanes"][0]["text"].as_str().unwrap().to_string()).collect::<Vec<_>>()
    };
    assert_eq!(texts("값 | $ | 전후\n가 | 10 | 20\n나 | 100 | 50"), ["$10 → $20", "$100 → $50"]);
    assert_eq!(texts("기온 | 도 | 범위\n월 | -5 | 4"), ["−5 ~ 4도"]);
    assert_eq!(texts("독서 | 권 | 달성\n1월 | 7 | 5\n2월 | 3 | 0\n3월 | - | 5"), ["140%", "3권", "값 없음"]);
    assert_eq!(texts("통장 | 만원 | 증감\n시작 | 300\n월급 | 280\n월세 | -85\n남은 돈 | 495"), ["300만원", "+280만원", "−85만원", "495만원"]);
}

#[test]
fn piles_and_their_names_wear_the_same_tone() {
    let g = make("매출 | 만원 | 쌓기 | 작년 | 올해\n커피 | 80 | 110\n빵 | 40 | 60", "").0.unwrap();
    let tones = |v: &Value, k: &str| v.as_array().unwrap().iter().map(|x| if k.is_empty() { x[2].clone() } else { x[k].clone() }).collect::<Vec<_>>();
    assert_eq!((tones(&g["cols"][0]["bars"], ""), tones(&g["legend"], "tone")), (vec![json!(1), json!(0)], vec![json!(1), json!(0)]));
}

#[test]
fn time_keeps_its_own_spacing_and_words() {
    let marks = |body: &str| make(body, "").0.unwrap()["marks"].as_array().unwrap().iter().map(|m| m["text"].as_str().unwrap().to_string()).collect::<Vec<_>>();
    assert_eq!(marks("준비 | | 기간\n자료 | D-7 | D-3\n연습 | D-3 | D-0"), ["D-7", "D-4", "D-day"]);
    assert_eq!(marks("Plan | | gantt\nA | week 1 | week 3\nB | week 3 | week 5"), ["week 1", "week 3", "week 5"]);
    let over = make("공사 | | 기간\n목공 | 12월 29일 | 1월 9일\n도배 | 1월 10일 | 1월 12일\n입주 | 1월 15일", "").0.unwrap();
    assert_eq!((&over["rows"][0]["lanes"][0]["bars"][0][0], &over["rows"][2]["lanes"][0]["dots"]), (&json!(0.0), &json!([[1.0, 0]])), "해를 넘겨도");
    let line = make("몸무게 | kg | 선\n12월 1일 | 70\n12월 2일 | 69\n12월 20일 | 66", "").0.unwrap();
    assert!(line["xs"][1].as_f64().unwrap() < 0.1);
}

#[test]
fn a_long_line_keeps_its_peak_and_its_gaps() {
    let body = (0..2000).map(|i| format!("{i} | {}", if i == 777 { 1000 } else { i % 7 })).collect::<Vec<_>>().join("\n");
    let g = make(&format!("값 | | 선\n{body}"), "").0.unwrap();
    assert!(g["x"].as_array().unwrap().len() <= POINTS + 2 && g["say"].to_string().contains("1,000"));
    let g = make("기온 | 도 | 선\n1일 | 3\n2일 | -\n3일 | 5\n4일 | 6", "").0.unwrap();
    assert!(g["lines"][0]["pts"][1].is_null());
}

#[test]
fn a_long_list_folds_and_its_table_is_cut() {
    let body = (0..400).map(|i| format!("아주 긴 이름을 가진 항목 {i} | {i}")).collect::<Vec<_>>().join("\n");
    let (g, table) = make(&format!("목록 | 명 | 막대\n{body}"), "");
    let g = g.unwrap();
    assert_eq!((&g["fold"], g["rows"].as_array().unwrap().len(), table.len(), g["note"].is_string()), (&json!(FOLD), 400, TABLE + 1, true));
}

#[test]
fn a_block_carries_the_old_chart_only_when_it_says_the_same() {
    let b = block("```차트 비율", "지출 | 원\n식비 | 42만\n주거 | 80만").unwrap();
    assert_eq!((&b["t"], &b["graph"]["form"], &b["chart"], &b["rows"][1]), (&json!("table"), &json!("share"), &Value::Null, &json!(["식비", "42만"])));
    let b = block("```차트", "월세 | 만원 | 막대\n강남 | 120\n마포 | 85").unwrap();
    assert_eq!((&b["graph"]["form"], &b["chart"]["style"]), (&json!("bar"), &json!("bar")));
}

/// 자리는 모두 0~1 이고 줄마다의 수가 맞는다.
fn sound(g: &Value) -> bool {
    fn places(v: &Value) -> bool {
        match v {
            Value::Object(o) => o.values().all(places),
            Value::Array(a) => a.iter().all(places),
            Value::Number(n) if n.is_f64() => (0.0..=1.0).contains(&n.as_f64().unwrap()),
            _ => true,
        }
    }
    let len = |v: &Value| v.as_array().map_or(0, Vec::len);
    let each = |v: &Value, ok: &dyn Fn(&Value) -> bool| v.as_array().is_some_and(|a| !a.is_empty() && a.iter().all(ok));
    places(g)
        && match g["kind"].as_str().unwrap() {
            "line" => len(&g["x"]) == len(&g["say"]) && each(&g["lines"], &|l| len(&l["pts"]) == len(&g["x"])),
            "columns" => len(&g["say"]) == len(&g["cols"]),
            "grid" => len(&g["say"]) == len(&g["rows"]) && each(&g["rows"], &|r| len(&r["cells"]) == len(&g["cols"])),
            "scatter" => len(&g["say"]) == len(&g["pts"]) && g["show"].as_array().unwrap().iter().all(|i| (i.as_u64().unwrap() as usize) < len(&g["pts"])),
            "rows" => each(&g["rows"], &|r| len(&r["lanes"]) > 0),
            "share" => (g["parts"].as_array().unwrap().iter().map(|p| p["f"].as_f64().unwrap()).sum::<f64>() - 1.0).abs() < 0.01,
            _ => each(&g["charts"], &sound),
        }
}

#[test]
fn whatever_comes_is_drawn_inside_its_frame() {
    let names = [
        "월",
        "1월",
        "12월 3일",
        "2026-02-30",
        "아주아주 길고 띄어쓰기도 있는 이름 ",
        "",
        "*",
        "**굵게**",
        "* 짚음",
        "기준선",
        "합계",
        "<b>x</b>",
        "Q1",
        "|",
        "\\",
        "한\t글",
    ];
    let cells = [
        "0",
        "-0",
        "1",
        "-1",
        "3.14159",
        "1e9",
        "99999999999999999",
        "0.0000001",
        "-1,234,567.89",
        "",
        "-",
        "모름",
        "NaN",
        "inf",
        "3/4",
        "50%",
        "120%",
        "9천조",
        "12월 1일",
        "13월 40일",
        "09:30",
        "25:99",
        "2시간",
        "$5",
        "(3)",
        "값",
        "٣",
        "²",
        "5~7",
        "--3",
        "1.2.3",
        "\0",
    ];
    let mut seed = 1226u64;
    let mut any = |n: usize| {
        seed = seed.wrapping_mul(6364136223846793005).wrapping_add(1442695040888963407);
        (seed >> 33) as usize % n
    };
    let mut seen = std::collections::HashSet::new();
    for _ in 0..1500 {
        let (wide, rows, tame) = ([0, 1, 1, 2, 2, 3, 5, 14, 40][any(9)], [0, 1, 2, 3, 5, 8, 13, 40][any(8)], any(5) < 3);
        let kinds = WORDS[any(14)].2;
        let kind = if any(3) == 0 { "" } else { kinds.split(' ').next().unwrap() };
        let mut lines = vec![format!("{} | {} | {kind}", names[any(16)], ["", "원", "%", "$", "만원"][any(5)])];
        for i in 0..rows {
            let mut line = if any(2) == 0 { names[any(16)].to_string() } else { format!("항목{i}") };
            for _ in 0..wide {
                line += &if tame { format!(" | {}", any(100_000) as f64 / 100.0) } else { format!(" | {}", cells[any(32)]) };
            }
            lines.push(line);
        }
        let body = lines.join("\n");
        let (g, table) = make(&body, "");
        assert!(table.iter().all(|r| r.len() == table[0].len()), "{body}");
        if let Some(g) = g {
            assert!(sound(&g), "{body}\n{g}");
            seen.insert(g["form"].to_string());
        }
    }
    assert_eq!(seen.len(), WORDS.len(), "모든 모양이 나왔다: {seen:?}");
}
