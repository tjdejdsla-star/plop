//! 이어진 것과 그 형편: 짝지은 폰, AI 마다의 사용량과 한도, 맡긴 키, 기억한 권한, 켜고 끄는 프로그램, 살필 문제.
use super::auto::obj;
use crate::place::Links;
use crate::world::{Ai, World, CARBON, CLUB, FABLE, NEON, OPUS, SHOP, SONNET};
use base64::prelude::*;
use plop_core::diag;
use plop_core::prelude::*;
use plop_core::store::NewMsg;
use plop_core::util::sha256_hex;
use std::path::Path;

/// 짝지은 폰 셋. 몸통이 켜질 때 읽으므로 켜기 앞에 적는다.
/// 열쇠는 자료 폴더 안의 파일로만 둔다. 이 컴퓨터의 열쇠 보관함에는 아무것도 적지 않는다.
pub fn phones(data: &Path, ko: bool) -> std::io::Result<()> {
    let digest = |mark: &str, more: &[u8]| -> Vec<u8> {
        let hex = sha256_hex(&[mark.as_bytes(), more].concat());
        (0..32).filter_map(|i| u8::from_str_radix(&hex[i * 2..i * 2 + 2], 16).ok()).collect()
    };
    let device = |name: &str, kind: &str, app: &str, days: f64, mins: f64, via: &str| {
        let key = digest("demo-phone/", name.as_bytes());
        json!({
            "id": &BASE64_URL_SAFE_NO_PAD.encode(digest("plop-device/1", &key))[..12], "pub": BASE64_URL_SAFE_NO_PAD.encode(&key), "name": name, "kind": kind, "app": app,
            "lang": if ko { "ko" } else { "en" }, "added": (now() - days * 86_400.0) as i64, "seen": (now() - mins * 60.0) as i64, "via": via,
        })
    };
    let link = data.join("link");
    let home = std::fs::canonicalize(data)?;
    write_file(&link.join("home.json"), json!({"v": 1, "id": "demo-home", "home": home}).to_string().as_bytes())?;
    write_file(&data.join("secrets").join(sha256_hex(b"link/demo-home")), &[digest("demo-home/", b"key"), digest("demo-home/", b"room")].concat())?;
    let t = |a: &'static str, b: &'static str| if ko { a } else { b };
    let all = [
        device(t("하린의 아이폰", "Harin's iPhone"), "iPhone", "1.18.0", 41.0, 3.0, "lan"),
        device(t("주방 아이패드", "Kitchen iPad"), "iPad", "1.17.2", 20.0, 60.0 * 26.0, "relay"),
        device(t("예전 폰", "Old phone"), "iPhone", "1.12.0", 160.0, 60.0 * 24.0 * 96.0, "relay"),
    ];
    write_file(&link.join("devices.json"), json!({"v": 1, "devices": all}).to_string().as_bytes())
}

pub fn fill(w: &World, links: Links) {
    usage(w, links);
    keys(w);
    allowed(w);
    notices(w);
    diag::raise(
        &w.app,
        diag::data(
            "data:backup",
            w.t("백업", "Backup"),
            w.t(
                "백업 폴더에 사흘째 적지 못했어요. 드라이브 앱이 켜져 있는지 봐 주세요.",
                "The backup folder has not been written for three days. Check that the drive app is running.",
            )
            .into(),
        ),
    );
}

/// 한 달치 일한 기록과 AI 마다의 한도. 클로드의 5시간 창은 거의 찼고, 한 모델의 주간 한도는 다 찼다.
fn usage(w: &World, links: Links) {
    let s = w.s();
    let who: [(Ai, i64, i64); 5] = [(OPUS, 52_000, 7_400), (SONNET, 21_000, 3_100), (NEON, 34_000, 4_200), (CARBON, 12_000, 1_900), (FABLE, 88_000, 12_600)];
    for d in 1..30i64 {
        let at = now() - d as f64 * 86_400.0;
        for (i, (ai, tokens_in, tokens_out)) in who.iter().enumerate() {
            // 쉬는 날과 바쁜 날이 있게 날과 AI 로 정해지는 고른 흔들림
            let sway = ((d * 7 + i as i64 * 13) * 37) % 100;
            if sway < 28 {
                continue;
            }
            let (inn, out) = (tokens_in * sway / 60, tokens_out * sway / 60);
            let took = 90.0 + sway as f64 * 6.0;
            s.x(
                "INSERT INTO runs(job_id,kind,started,finished,input_tokens,output_tokens,cache_read,cache_write,cost,duration_ms,turns,gemini,ok,engine,model) VALUES(NULL,'work',?,?,?,?,?,?,?,?,?,0,1,?,?)",
                rusqlite::params![at, at + took, inn, out, inn * 6, inn / 4, (inn as f64 * 3.0 + out as f64 * 15.0) / 1e6, (took * 1000.0) as i64, 6 + sway / 8, ai.0, ai.2],
            );
        }
    }
    let t = now();
    let window = |pct: i64, hours: f64, status: &str| json!({"pct": pct, "reset": t + hours * 3600.0, "status": status, "seen": t});
    s.set("limit_five", window(88, 1.4, "allowed_warning"));
    s.set("limit_week", window(64, 68.0, "allowed"));
    s.set("limit_week_fable", window(100, 68.0, "rejected"));
    for (h, five, week) in [(4.0, 12, 55), (3.0, 34, 58), (2.0, 57, 60), (1.0, 73, 62), (0.2, 88, 64)] {
        for (kind, pct, reset) in [("five", five, 1.4), ("week", week, 68.0)] {
            s.x("INSERT INTO limit_log(at,kind,pct,reset) VALUES(?,?,?,?)", (t - h * 3600.0, kind, pct, t + reset * 3600.0));
        }
    }
    let row = |name: &str, group: Option<&str>, pct: i64, hours: f64| {
        let mut r = json!({"name": name, "pct": pct, "reset": t + hours * 3600.0});
        if let Some(g) = group {
            r["group"] = json!(g);
        }
        r
    };
    let mut told = json!({
        "claude": {"at": t - 120.0, "plan": "max_5x", "account": "", "windows": []},
        "gemini": {"at": t - 300.0, "plan": "pro", "account": "", "windows": [row("5시간", None, 41, 3.2), row("이번 주", None, 27, 96.0), row("이번 주", Some("Claude·GPT"), 72, 96.0)]},
    });
    if links == Links::Ready {
        told["codex"] = json!({"at": t - 240.0, "plan": "plus", "account": "", "windows": [row("5시간", None, 18, 2.6), row("이번 주", None, 93, 30.0)]});
    }
    s.set("ai_usage", told);
}

/// 맡긴 키의 겉모습과 빌려 쓴 기록. 값은 지어낸 글이다.
fn keys(w: &World) {
    let s = w.s();
    let t = now();
    let key = |hosts: &[&str], auth: &str, ask: &str, uses: i64, more: Value| {
        let mut k = json!({"last4": "", "added": t - 40.0 * 86_400.0, "used": t - 3_600.0, "uses": uses, "hosts": hosts, "auth": auth, "ask": ask, "limit": 0});
        if let Some(k) = k.as_object_mut() {
            k.extend(obj(more));
        }
        k
    };
    s.set("keybox", json!({
        "weather": key(&["api.weather.example.com"], "query-key", "always", 214, json!({"last4": "7f2c", "limit": 1000, "tested": {"ok": true, "at": t - 86_400.0, "say": w.t("잘 돼요", "Works")}})),
        "map": key(&["maps.example.com"], "bearer", "once", 9, json!({"last4": "a81d", "empty_at": t - 7_200.0, "tested": {"ok": false, "at": t - 7_200.0, "say": w.t("잔액이 없대요", "Out of credit")}})),
        "books": key(&[], "bearer", "job", 0, json!({"last4": "0b93", "used": null})),
    }));
    for name in ["weather", "map", "books"] {
        write_file(&s.dir.join("secrets").join(sha256_hex(format!("keybox/{name}").as_bytes())), format!("demo-{name}-value").as_bytes())
            .expect("보기 키를 적어요");
    }
    let job = w.job_named(w.t("3박 4일 일정 초안", "Four-day itinerary draft"));
    for (h, name, host, code, note) in [
        (1.0, "weather", "api.weather.example.com", 200, ""),
        (2.0, "map", "maps.example.com", 402, "잔액이 없어요"),
        (26.0, "weather", "api.weather.example.com", 200, ""),
    ] {
        s.x(
            "INSERT INTO key_uses(at,job,key,host,path,method,code,tin,tout,ms,note) VALUES(?,?,?,?,?,?,?,?,?,?,?)",
            rusqlite::params![t - h * 3600.0, job, name, host, "/v1/forecast", "GET", code, 0, 0, 240, note],
        );
    }
}

/// 한 번 허용해 기억한 것과, 스레드·프로젝트·AI 마다 따로 정한 단계.
fn allowed(w: &World) {
    let t = now();
    let memo = |title: &str, what: &str, days: f64, count: i64, cat: &str| json!({"title": title, "what": what, "at": t - days * 86_400.0, "count": count, "last": t - 7_200.0, "cat": cat});
    w.s().set(
        "remembered",
        json!({
            "cmd:npm run build": memo(w.t("명령 실행: npm run build", "Run: npm run build"), "npm run build", 12.0, 17, "run"),
            "web:docs.example.com": memo(w.t("웹 페이지 열기: docs.example.com", "Open docs.example.com"), "https://docs.example.com", 5.0, 6, "net"),
            "cmd:git push": memo(w.t("GitHub 에 올리기", "Push to GitHub"), "git push", 2.0, 1, "send"),
        }),
    );
    let thread = |title: &str| w.s().one("SELECT id FROM threads WHERE title=? ORDER BY id LIMIT 1", [title]).map(|r| r.i("id").to_string());
    let mut threads = Map::new();
    if let Some(id) = thread(w.t("모바일 메뉴 사진 크기", "Menu photos on phones")) {
        threads.insert(id, json!("auto"));
    }
    conf::save(json!({"perm_projects": {(w.name(CLUB)): "auto", (w.name(SHOP)): "manual"}, "perm_engines": {"gemini": "read"}, "perm_threads": threads}))
        .expect("설정을 적어요");
}

/// 알림과 다른 도우미의 말: 답을 기다리는 것, 때가 된 것, 문제, 조용한 보고.
fn notices(w: &World) {
    let msg = |ago: f64, kind: &str, level: i64, text: &str, quiet: bool, options: Value| {
        w.at(ago);
        w.s().msg_send(NewMsg {
            agent: "home".into(),
            label: Some("plop".into()),
            text: text.into(),
            kind: kind.into(),
            level: Some(level),
            quiet,
            options,
            ..NewMsg::default()
        });
    };
    msg(300.0, "report", 5, w.t("어제 끝난 일 셋, 새로 온 후기 둘이에요.", "Three jobs finished yesterday and two new reviews came in."), true, Value::Null);
    msg(
        130.0,
        "alert",
        3,
        w.t("지도 키의 잔액이 떨어졌어요. 키 화면에서 확인해 주세요.", "The map key is out of credit. Please check the keys screen."),
        false,
        Value::Null,
    );
    msg(48.0, "info", 2, w.t("기차표 예매가 열릴 시간이에요.", "Train ticket sales open now."), false, Value::Null);
    msg(
        9.0,
        "ask",
        1,
        w.t("오늘 저녁 7시 모임에 몇 명이 온다고 적어 둘까요?", "How many people should I write down for tonight at 7?"),
        false,
        json!([w.t("넷", "Four"), w.t("다섯", "Five"), w.t("여섯", "Six")]),
    );
    clock::back();
}
