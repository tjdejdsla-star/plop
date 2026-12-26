//! 한 차례에 함께 부른 것, 그리고 자기 AI 와 하는 대화.
use super::*;

const OLD: &str = "https://a.test/one";
const NEW: &str = "https://a.test/two";
const NAMES: &str = "textbox \"이름\" [ref_1]";

/// navigate 와 read_page 를 함께 부른 뒤 답이 order 차례로 온다. 그 이름으로 칸을 채울 수 있나.
struct Both<'a> {
    order: &'a [&'a str],
    first: [&'a str; 2],
    new: &'a str,
    seen: &'a str,
    failed: bool,
    between: bool,
}

const TWO: Both = Both { order: &["navigate", "read_page"], first: ["navigate", "read_page"], new: NEW, seen: NEW, failed: false, between: false };

fn both(b: Both) -> bool {
    let s = at(OLD).see("ref_9 button \"보기\"");
    let input = |t: &str| if t == "navigate" { json!({"url": NEW}) } else { json!({}) };
    b.first.iter().for_each(|t| s.begin(t, t, &input(t)));
    s.ask("navigate", "navigate", &input("navigate"));
    if b.between {
        let click = json!({"action": "left_click", "ref": "ref_9"});
        s.begin("c", "computer", &click);
        s.gate.with(1, |j| {
            let got = super::super::Found { role: "button".into(), name: "보기".into(), tail: String::new() };
            j.tabs.get_mut("7").unwrap().refs.insert("ref_9".into(), got)
        });
        s.ask("c", "computer", &click);
    }
    for t in b.order {
        let text = if *t == "navigate" { format!("Navigated{}", tabs(b.new)) } else { format!("{NAMES}{}", tabs(b.seen)) };
        s.end(t, &text, b.failed && *t == "navigate");
    }
    s.fill("ref_1", "가").is_none()
}

#[test]
fn a_page_read_together_with_the_move_to_it_is_known() {
    const BACK: &[&str] = &["read_page", "navigate"];
    assert!(both(TWO));
    assert!(!both(Both { order: BACK, ..TWO }) && !both(Both { order: BACK, seen: OLD, ..TWO }), "답이 뒤바뀌어 오면 다시 찾는다");
    let read_first = ["read_page", "navigate"];
    assert!(!both(Both { first: read_first, ..TWO }) && !both(Both { order: BACK, seen: OLD, first: read_first, ..TWO }));
    assert!(
        !both(Both { new: OLD, seen: OLD, ..TWO })
            && !both(Both { seen: OLD, ..TWO })
            && !both(Both { seen: "https://a.test/three", ..TWO })
            && !both(Both { failed: true, ..TWO })
    );
    assert!(!both(Both { order: &["navigate"], ..TWO }) && !both(Both { between: true, ..TWO }));
}

/// 1 navigate, 2 find, 3 또 옮겨 가기. 2에서 본 단추를 누를 수 있나.
fn twice(third: &str, order: &[&str], url3: &str) -> bool {
    let s = at(OLD).see("없음");
    let first = json!({"url": NEW});
    let last = if third == "navigate" { json!({"url": url3}) } else { json!({"actions": [{"name": "navigate", "input": {"tabId": 7, "url": url3}}]}) };
    s.begin("1", "navigate", &first);
    s.begin("2", "find", &json!({}));
    s.begin("3", third, &last);
    s.ask("1", "navigate", &first);
    s.ask("3", third, &last);
    for c in order {
        let what = if *c == "2" { "ref_1 button \"다음\"" } else { "ok" };
        s.end(c, &format!("{what}{}", tabs(if *c == "3" { url3 } else { NEW })), false);
    }
    s.press("ref_1").is_none()
}

#[test]
fn moves_that_overlap_leave_nothing_known() {
    assert!(!twice("browser_batch", &["1", "2"], NEW) && !twice("navigate", &["1", "3", "2"], NEW));
    assert!(!twice("navigate", &["3", "1", "2"], "https://a.test/three") && !twice("navigate", &["1", "2"], NEW));
}

const GEM: &str = "https://gemini.google.com/app/ab12";
const NOTE: &str = "https://notebooklm.google.com/notebook/ab-12";
const NBK: &str = "https://notebook.google.com/notebook/ab-12";
const ASK: &str = "ref_1 textbox \"Gemini 프롬프트 입력\"";
const SEND: &str = "ref_1 button \"메시지 보내기\"";
const QUERY: &str = "ref_2 textbox \"쿼리 상자\"";

/// 말을 적어 둔 대화 화면
fn chat(url: &str, say: &str) -> Page {
    let s = at(url).see(&format!("ref_8 textbox \"{}\"", if url.contains("gemini") { "Gemini 프롬프트 입력" } else { "쿼리 상자" }));
    s.fill("ref_8", say);
    s
}

fn on(url: &str, line: &str) -> Option<No> {
    chat(url, "고양이 영상 만들어 줘").see(&format!("ref_1 {line}")).press("ref_1")
}

#[test]
fn a_word_to_ones_own_ai_may_be_sent() {
    for url in [GEM, NOTE, "https://gemini.google.com/app", "https://gemini.google.com/u/1/app", "https://gemini.google.com/app/ab12?hl=ko"] {
        all(&["메시지 보내기", "Send message", "업로드 및 도구", "Upload & tools"], |n| on(url, &format!("button \"{n}\"")).is_none());
    }
    all(
        &[
            "menuitem \"도구 더보기\"",
            "menuitem \"More tools\"",
            "menuitemcheckbox \"동영상 만들기\"",
            "menuitemcheckbox \"Create video\"",
            "menuitemcheckbox \"음악 만들기\"",
            "menuitemcheckbox \"이미지 만들기\"",
            "button \"close 동영상\"",
            "button \"형식\"",
            "button \"Format\"",
            "button \"가로세로 비율, 가로 모드(16:9)\"",
            "button \"Aspect ratio, Landscape (16:9)\"",
            "menuitem \"동영상 다운로드\"",
            "menuitem \"Download video\"",
            "menuitem \"세로 모드(9:16)\"",
            "menuitem \"Portrait (9:16)\"",
        ],
        |l| on(GEM, l).is_none(),
    );
    assert!(on(NBK, "button \"노트북 만들기\"").is_none());
    for url in [NOTE, NBK] {
        assert!(chat(url, "가").see(&format!("ref_1 button \"제출\"\n{QUERY}")).press("ref_1").is_none());
        assert!(mine(&button(url, "제출").press("ref_1")) && mine(&at(url).see(&format!("ref_1 link \"제출\"\n{QUERY}")).press("ref_1")));
    }
    let away = [GEM, "https://a.test/notebook/ab", "https://notebook.google.com.evil.test/notebook/ab", "https://notebook.google.com/share/ab"];
    all(&away, |u| mine(&at(u).see(&format!("ref_1 button \"제출\"\n{QUERY}")).press("ref_1")));
    assert!(chat(GEM, "가").see(SEND).press_saying("ref_1", "메시지를 보내기").is_none());
}

#[test]
fn files_and_other_apps_are_not_handed_to_it() {
    all(
        &[
            "menuitem \"파일. 문서, 데이터, 코드 파일\"",
            "menuitem \"Files. Docs, data, code\"",
            "menuitem \"Drive에서 파일 추가. Sheets, Docs, Slides\"",
            "menuitem \"업로드 더보기\"",
            "menuitem \"More uploads\"",
            "switch \"개인 인텔리전스\"",
            "switch \"Personal Intelligence\"",
            "button \"소스 업로드\"",
            "checkbox \"개인 인텔리전스\"",
            "radio \"Drive\"",
            "combobox \"파일 고르기\"",
            "menuitem \"사진\"",
            "menuitem \"코드 불러오기\"",
            "menuitemcheckbox \"Deep Research\"",
            "switch \"앱 활동\"",
        ],
        |l| mine(&on(GEM, l)),
    );
    assert!(mine(&at(GEM).see("ref_1 combobox \"Google Drive\"").fill("ref_1", "x")));
    all(&["file_upload", "upload_image"], |t| mine(&at(GEM).see("없음").act(t, json!({"ref": "ref_1"}))));
    all(&["Create public link", "링크 만들기", "크레딧 추가", "Get more credits", "앱 연결", "Export to Docs"], |n| {
        on(GEM, &format!("button \"{n}\"")).is_some()
    });
    let menu = |then: &[&str]| {
        let mut s = button(GEM, "업로드 및 도구");
        s.press("ref_1");
        for (i, l) in then.iter().enumerate() {
            s = s.see(&format!("ref_1 {l}"));
            if i + 1 < then.len() {
                s.press("ref_1");
            }
        }
        s.press("ref_1")
    };
    for role in ["option", "listitem", "menuitemradio", "radio", "checkbox", "button", "link", "tab", "generic"] {
        all(&["Google 캘린더", "Google Docs", "처음 보는 것"], |n| menu(&[&format!("{role} \"{n}\"")]).is_some());
    }
    assert!(menu(&["menuitem \"도구 더보기\"", "option \"처음 보는 것\""]).is_some() && menu(&["menuitemcheckbox \"동영상 만들기\""]).is_none());
    assert!(menu(&["menuitemcheckbox \"동영상 만들기\"", "button \"형식\""]).is_none());
}

#[test]
fn only_the_very_page_and_the_very_name_open() {
    let fake = [
        "http://gemini.google.com/app",
        "https://gemini.google.com.evil.test/app",
        "https://xgemini.google.com/app",
        "https://x.gemini.google.com/app",
        "https://gemini.google.com@evil.test/app",
        "https://evil.test/gemini.google.com/app",
        "https://gemini.google.com:8443/app",
        "https://gemini.google.com./app",
        "https://gemini-google.com/app",
        "https://www.google.com/app",
        "https://gemini.google.com/share/ab12",
        "https://gemini.google.com/app/checkout",
        "https://GEMINI.google.com.test/app",
        "https://mail.google.com/mail",
        "https://gemini.google.com/app/ab12?q=abc",
    ];
    for url in fake {
        all(&["메시지 보내기", "Send message", "업로드 및 도구"], |n| on(url, &format!("button \"{n}\"")).is_some());
    }
    all(
        &[
            "보내기",
            "메시지 보내기 및 공유",
            "메시지\u{200b} 보내기",
            "메시지  보내기!",
            "Send",
            "send message",
            "업로드",
            "소스 업로드",
            "파일 업로드",
            "공유",
            "대화 공유",
            "게시",
            "공개",
            "삭제",
            "대화 삭제",
            "업그레이드",
            "Google AI Ultra 구독",
            "앱 연결 허용",
        ],
        |n| on(GEM, &format!("button \"{n}\"")).is_some(),
    );
    let odd = ["link \"메시지 보내기\" href=\"/x\"", "button \"메시지 보내기\" (iframe https://evil.test)", "button \"메시지 보내기\" in \"대화 공유\""];
    all(&odd, |l| on(GEM, l).is_some());
    assert!(on(NBK, "button \"제출\" in \"의견 보내기\"").is_some());
    all(&["대화 삭제", "결제하기", "Publish the video"], |w| mine(&chat(GEM, "가").see(SEND).press_saying("ref_1", w)));
    assert!(chat(GEM, "가").read("iframe \"ads\" [ref_9]\n  button \"메시지 보내기\" [ref_1]").press("ref_1").is_some(), "틀 아래 줄의 단추");
    assert!(chat(GEM, "가").read("iframe \"ads\" [ref_9]\nbutton \"메시지 보내기\" [ref_1]").press("ref_1").is_none(), "틀 밖의 단추");
    assert!(at(GEM).see(SEND).moved("https://evil.test/app").see(SEND).press("ref_1").is_some());
}

fn keyed(front: &str) -> String {
    format!("{front}{}", "a1B2".repeat(9))
}

#[test]
fn a_key_is_never_written_to_it() {
    let keys = [
        keyed(&["gh", "p_"].concat()),
        ["-----BEGIN ", "PRIVATE KEY-----"].concat(),
        "password: abcd".into(),
        "비밀번호=1234".into(),
        "{\"api_key\": \"abcd1234\"}".into(),
        "aws_secret_access_key = abcd".into(),
        "pass\u{200b}word: abcd".into(),
        "@Gmail 에서 찾아 줘".into(),
        ["sk-abcd", "efgh1234"].concat(),
    ];
    for k in &keys {
        let s = at(GEM).see("ref_1 textbox \"Enter a prompt for Gemini\"\nref_3 textbox \"대화 이름\"");
        assert!(mine(&s.fill("ref_1", k)) && mine(&s.fill("ref_3", k)), "{k}");
        s.press("ref_1");
        assert!(mine(&s.typed(&format!("이것 봐 줘 {k}"))), "{k}");
    }
    let s = at(GEM).see(ASK);
    s.press("ref_1");
    assert!(s.typed("열쇠는 gh").is_none() && mine(&s.typed(&keyed("p_"))), "나눠 적은 열쇠");
    let tail = "abcdefgh12345678";
    let run = |todo: &[&str]| {
        let mut s = at(GEM).see(ASK);
        let mut last = None;
        for t in todo {
            last = match t.split_once(' ') {
                Some(("type", w)) => s.typed(w),
                Some(("key", w)) => s.key(w),
                Some(("fill", w)) => s.fill("ref_1", w),
                _ => {
                    s = if s.gate.with(1, |j| j.tabs["7"].refs.is_empty()) { s.see(ASK) } else { s };
                    s.press("ref_1")
                }
            };
        }
        last
    };
    let type_tail = format!("type {tail}");
    for todo in [
        vec!["click", "type 안녕\nsk-"],
        vec!["click", &type_tail, "click", "type sk-", "key Return"],
        vec!["click", "type 비밀번호", "key space"],
        vec!["click", "type @", "key Return"],
        vec!["click", "type @ Gmail"],
    ] {
        assert!(run(&todo).is_some(), "{todo:?}");
    }
    for todo in [
        vec!["click", "type 고양이 영상 만들어 줘", "key Return"],
        vec!["fill 고양이 영상", "click", "key Return"],
        vec!["click", "type 고양이 ", "type 영상", "key Return"],
        vec!["click", "type 고양이 영상\n"],
        vec!["click", "type 하나", "key Return", "click", "type 둘", "key Return"],
        vec!["fill task-oriented 수업과 risk-assessment 설명", "click", "key Return"],
        vec!["fill a@b.kr 주소가 적힌 토큰 그림", "click", "key Return"],
    ] {
        assert!(run(&todo).is_none(), "{todo:?}");
    }
}

#[test]
fn nothing_is_sent_while_the_box_is_unknown() {
    assert!(how(&at(GEM).see(SEND).press("ref_1")) && how(&chat(GEM, " ").see(SEND).press("ref_1")));
    let then = |acts: &[(&str, &str)]| {
        let s = at(GEM).see(ASK);
        s.fill("ref_1", "고양이 ");
        s.press("ref_1");
        for (how, text) in acts {
            s.act("computer", json!({"action": how, "text": text}));
        }
        s.key("Return")
    };
    all(&["cmd+v", "ctrl+v", "meta+v", "shift+Insert", "cmd+z", "Left", "Home", "BackSpace", "Delete", "cmd+a", "a", "Escape"], |k| how(&then(&[("key", k)])));
    assert!(how(&then(&[("key", "cmd+v"), ("type", "그림")])) && how(&then(&[("type", "그림")])), "어디에 붙는지 모른다");
    let s = at(GEM).see(&format!("{ASK}\nref_2 button \"메시지 보내기\""));
    s.press("ref_1");
    s.key("cmd+v");
    s.fill("ref_1", "새로 쓴 말");
    assert!(s.press("ref_2").is_none(), "새로 쓰면 다시 보낼 수 있다");
    let s = chat(GEM, "가");
    s.go("https://gemini.google.com/app");
    let s = s.see(SEND);
    assert!(how(&s.press("ref_1")) && how(&s.moved("https://gemini.google.com/app/zz").see(SEND).press("ref_1")));
}

/// 붙여넣은 뒤 옮겨 가면 문이 아는 말
fn after_move(url: &str, new: &str, failed: bool, paste: bool) -> Option<String> {
    let s = at(GEM).see(ASK);
    s.press("ref_1");
    s.key("cmd+v");
    s.begin("n", "navigate", &json!({ "url": url }));
    s.ask("n", "navigate", &json!({ "url": url }));
    if paste {
        s.key("cmd+v");
    }
    s.end("n", &format!("ok{}", tabs(new)), failed);
    s.say()
}

#[test]
fn only_a_page_surely_opened_anew_has_an_empty_box() {
    let next = "https://gemini.google.com/app";
    let hash = format!("{GEM}#x");
    assert_eq!(after_move(next, next, false, false).as_deref(), Some(""));
    for (url, new, failed, paste) in [
        (next, next, true, false),
        (GEM, GEM, false, false),
        (&hash, &hash, false, false),
        (next, next, false, true),
        ("back", next, false, false),
        ("forward", next, false, false),
    ] {
        assert_eq!(after_move(url, new, failed, paste), None, "{url}");
    }
    let s = at("https://a.test/x").see("없음");
    s.key("cmd+v");
    assert_eq!(s.say(), None);
}

#[test]
fn a_failed_write_is_remembered_as_maybe_written() {
    let write = |s: &Page, id: &str, r: &str, v: &str| s.whole(id, "form_input", json!({"ref": r, "value": v}), "실패", true);
    let s = at(GEM).see(ASK);
    write(&s, "f", "ref_1", "가");
    let s = s.see(ASK);
    assert!(s.press("ref_1").is_none() && s.typed("고양이").is_none() && s.key("Return").is_none(), "빈칸에 못 적었으면 쳐서 적고 보낼 수 있다");
    let s = at(GEM).see(ASK);
    write(&s, "f", "ref_1", "열쇠 gh");
    let s = s.see(ASK);
    s.press("ref_1");
    assert!(mine(&s.typed(&keyed("p_"))), "못 적었다는 말과 이어지는 열쇠");
    for (v, bad) in [("a1B2".repeat(9), true), ("가".to_string(), false)] {
        let mut s = at(GEM).see(ASK);
        for (id, x) in [("p", v.as_str()), ("q", "나")] {
            write(&s, id, "ref_1", x);
            s = s.see(ASK);
        }
        s.press("ref_1");
        let got = s.typed(&["gh", "p_"].concat());
        assert!(if bad { mine(&got) } else { got.is_none() }, "{v}");
    }
    // 겹쳐 적다가 모두 실패했거나, 적던 칸이나 다른 칸에서 실패했으면 모르는 것이다
    let s = at(GEM).see(ASK);
    s.press("ref_1");
    s.key("cmd+v");
    let mut s = s;
    for (id, v) in [("a", ""), ("b", "가")] {
        let input = json!({"ref": "ref_1", "value": v});
        s.begin(id, "form_input", &input);
        s = s.see(ASK);
        s.ask(id, "form_input", &input);
    }
    s.end("a", "실패", true);
    s.end("b", "실패", true);
    assert_eq!(s.say(), None);
    for (tool, input) in [("form_input", json!({"ref": "ref_1", "value": "가"})), ("computer", json!({"action": "type", "text": "가"}))] {
        let s = at(GEM).see(ASK);
        s.fill("ref_1", "고양이 ");
        s.press("ref_1");
        s.whole("f", tool, input, "실패", true);
        assert!(how(&s.see("ref_2 button \"메시지 보내기\"").press("ref_2")), "{tool}");
    }
    let s = at(GEM).see(&format!("{ASK}\nref_3 textbox \"대화 이름\""));
    s.fill("ref_1", "열쇠 gh");
    write(&s, "o", "ref_3", "이름");
    assert_eq!(s.say(), None);
    s.see(ASK).press("ref_1");
}
