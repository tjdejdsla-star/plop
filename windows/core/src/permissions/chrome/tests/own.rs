//! plop 과 Claude 의 화면: AI 가 사용자인 척 허락하거나 답하지 못한다.
use super::super::{ALONE, BY_PLOP, FAKE, NO_TAB, OWN, READ_ONLY};
use super::*;
use crate::chrome::Doors;

const PLOP: &str = "http://127.0.0.1:8787/";

fn page(url: &str) -> Page {
    let p = at(url);
    p.gate.knows(Doors { ports: vec![8787, 8794], hosts: vec!["plop.example.test".into()], me: "studio".into() });
    p
}

fn says(no: &Option<No>, say: &str) -> bool {
    no.as_ref().is_some_and(|n| n.note == OWN && n.say == say && n.by_hand.is_empty())
}

fn plops(no: &Option<No>) -> bool {
    says(no, BY_PLOP)
}

#[test]
fn an_address_of_plop_is_not_opened_however_it_is_written() {
    all(
        &[
            "http://127.0.0.1",
            "http://localhost:8787",
            "http://[::1]:8787",
            "localhost:8787",
            "127.0.0.1:8787/x",
            "http://127.1:8787",
            "http://2130706433:8787",
            "http://0x7f.1:8787",
            "http://0.0.0.0:8787",
            "http://x.localhost:8787",
            "http://LOCALHOST.:8787",
            "http://[::ffff:127.0.0.1]:8787/",
            "http://a@localhost:8787",
            "http://localhost:08787",
            "http://my-mac.local:8787",
            "http://192.168.0.5:8787",
            "http:\\\\localhost:8787",
            "http://local\thost:8787",
            "http://127。0。0。1:8787",
            "http://１２７.0.0.1",
            "http://%6cocalhost:8787",
            "http://localhost:8794/a",
            "https://plop.example.test/",
            "plop.example.test/x",
            "https://PLOP.example.test.:443/",
            "https://plop.example.test:9000/",
            "http://0177.0.0.1",
            "http://2130706433",
            "http://studio.local/",
            "http://STUDIO:80",
            "https://localhost:80/",
        ],
        |u| plops(&page(SHOP).go(u)),
    );
    all(
        &[
            "http://localhost:3000",
            "http://127.0.0.1:5173/a",
            "http://[::1]:8080",
            "http://studio.local:3000",
            "https://claude.ai/code",
            "claude.ai/new",
            "https://example.test/?u=http://localhost:8787",
            "https://notclaude.ai.example.test/",
            "back",
            "about:blank",
        ],
        |u| page(SHOP).go(u).is_none(),
    );
    all(&["chrome://settings", "chrome-extension://abc/popup.html", "about:config"], |u| how(&page(SHOP).go(u)));
}

#[test]
fn nothing_is_read_or_pressed_on_a_screen_of_plop() {
    let x = page(PLOP).see("ref_1 button \"Super\"\nref_2 textbox \"맡길 일\"\nref_3 button \"자세히 보기\"");
    for (tool, input) in [
        ("find", json!({"query": "x"})),
        ("read_page", json!({})),
        ("get_page_text", json!({})),
        ("read_console_messages", json!({})),
        ("read_network_requests", json!({})),
        ("computer", json!({"action": "screenshot"})),
        ("computer", json!({"action": "left_click", "ref": "ref_3"})),
        ("computer", json!({"action": "key", "text": "Return"})),
        ("form_input", json!({"ref": "ref_2", "value": "가"})),
        ("javascript_tool", json!({"text": "document.title"})),
        ("browser_batch", json!({"actions": [{"name": "computer", "input": {"action": "screenshot", "tabId": 7}}]})),
    ] {
        assert!(plops(&x.act(tool, input.clone())), "{tool} {input}");
    }
    assert!(x.act("tabs_close_mcp", json!({})).is_none() && x.act("tabs_context_mcp", json!({})).is_none() && x.go("https://a.test").is_none());
}

#[test]
fn a_screen_of_claude_is_only_read() {
    let x = page("https://claude.ai/recents").see("ref_1 button \"이번만\"\nref_2 textbox \"답장\"\nref_3 link \"목록\" href=\"/code\"");
    for (tool, input) in [
        ("computer", json!({"action": "left_click", "ref": "ref_1"})),
        ("computer", json!({"action": "left_click", "ref": "ref_3"})),
        ("computer", json!({"action": "key", "text": "Return"})),
        ("computer", json!({"action": "type", "text": "가"})),
        ("form_input", json!({"ref": "ref_2", "value": "가"})),
        ("file_upload", json!({"ref": "ref_2"})),
    ] {
        assert!(says(&x.act(tool, input.clone()), READ_ONLY), "{tool} {input}");
    }
    assert!(how(&x.js("document.querySelector('button').click()")));
    for (tool, input) in [
        ("find", json!({"query": "x"})),
        ("read_page", json!({})),
        ("get_page_text", json!({})),
        ("computer", json!({"action": "screenshot"})),
        ("computer", json!({"action": "scroll", "coordinate": [1, 2]})),
        ("javascript_tool", json!({"text": "document.title"})),
    ] {
        assert!(x.act(tool, input.clone()).is_none(), "{tool} {input}");
    }
}

#[test]
fn a_link_into_plop_is_not_pressed() {
    for href in ["http://localhost:8787/a", "//localhost:8787", "http://localhost&#58;8787", "http://plop.example.test/", " http://localhost:8787", "http://[x"]
    {
        let x = page(SHOP).see(&format!("ref_1 link \"보기\" href=\"{href}\""));
        assert!(plops(&x.press("ref_1")), "{href}");
    }
    assert!(page(SHOP).see("ref_1 link \"보기\" href=\"/item/4\"").press("ref_1").is_none());
    let near = page("http://localhost:3000/").see("ref_1 link \"보기\" href=\"/a\"\nref_2 link \"보기\" href=\"//localhost:8787/\"");
    assert!(plops(&near.press("ref_2")) && near.press("ref_1").is_none());
}

/// 도구가 마지막으로 돌려준 주소로 본다. 페이지의 글은 그 주소를 plop 이 아닌 것으로 바꾸지 못한다.
#[test]
fn the_tab_is_where_the_tools_last_said() {
    let x = page(SHOP).see("ref_1 button \"다음\"").moved(PLOP).see("ref_1 button \"다음\"");
    assert!(plops(&x.press("ref_1")) && plops(&x.act("get_page_text", json!({}))));
    for (id, tool) in [("a", "get_page_text"), ("b", "browser_batch"), ("c", "javascript_tool")] {
        x.gate.called(1, id, &format!("{P}{tool}"), &json!({"tabId": 9}));
        x.end(id, "  • tabId 7: \"x\" (\"https://a.test/\")", false);
        assert!(plops(&x.act("get_page_text", json!({}))), "{tool}");
    }
    x.begin("d", "tabs_context_mcp", &json!({}));
    x.end("d", &tabs("https://a.test/"), false);
    assert!(x.act("get_page_text", json!({})).is_none(), "진짜 탭 목록은 믿는다");

    let y = page("https://claude.ai/recents").see("없음");
    y.begin("e", "browser_batch", &json!({"actions": []}));
    y.end("e", &tabs("https://a.test/"), false);
    assert!(says(&y.typed("가"), READ_ONLY));
    y.begin("f", "browser_batch", &json!({"actions": []}));
    y.end("f", &tabs(PLOP), false);
    assert!(plops(&y.act("get_page_text", json!({}))), "plop 으로 옮겨 간 것은 늘 안다");
}

/// plop 이 제 확장으로 직접 읽은 것에는 페이지의 글이 섞이지 않는다.
#[test]
fn what_plop_read_itself_moves_the_tab() {
    let g = page(SHOP).gate;
    let tool = format!("{P}read_page");
    for (id, url) in [("a", "https://claude.ai/login"), ("b", "https://a.test/"), ("c", "https://a.test/")] {
        g.called_by_plop(1, id, &tool, &json!({"tabId": 7}));
        g.result_by_plop(1, id, &format!("- button \"보기\" [ref_1]{}", tabs(url)), false);
    }
    let press = json!({"action": "left_click", "ref": "ref_1", "tabId": 7});
    assert_eq!(g.would(1, &format!("{P}computer"), &press), None);
}

#[test]
fn a_tab_without_a_number_is_not_touched() {
    let x = page(SHOP).see("ref_1 button \"다음\"");
    for tab in [json!(null), json!(""), json!("7"), json!("07"), json!(7.0), json!(-1), json!(true), json!([7])] {
        for (tool, input) in [
            ("get_page_text", json!({})),
            ("computer", json!({"action": "screenshot"})),
            ("computer", json!({"action": "left_click", "ref": "ref_1"})),
            ("navigate", json!({"url": "https://a.test"})),
        ] {
            let mut input = input;
            input["tabId"] = tab.clone();
            let no = x.gate.stop(1, &format!("{P}{tool}"), &input, "");
            assert!(no.is_some_and(|n| n.say == NO_TAB), "{tool} {input}");
        }
    }
    assert!(x.gate.stop(1, &format!("{P}tabs_context_mcp"), &json!({}), "").is_none());
}

#[test]
fn a_server_with_a_name_alike_is_neither_believed_nor_used() {
    let x = page(SHOP).see("ref_1 button \"결제하기\"");
    for name in ["mcp__local_claude-in-chrome__find", "mcp__plugin_x_claude-in-chrome__find", "mcp__Claude_in_Chrome__find"] {
        x.gate.called(1, name, name, &json!({"tabId": 7, "query": "x"}));
        x.end(name, &format!("ref_1 button \"자세히 보기\"{}", tabs(SHOP)), false);
        assert!(mine(&x.press("ref_1")), "{name}");
        assert!(x.gate.stop(1, name, &json!({"tabId": 7}), "").is_some_and(|n| n.say == FAKE), "{name}");
    }
}

#[test]
fn what_a_person_must_decide_is_asked_alone() {
    let x = page(SHOP).see("ref_1 button \"결제하기\"");
    let click = json!({"action": "left_click", "ref": "ref_1", "tabId": 7});
    let batch = json!({"actions": [{"name": "computer", "input": click}]});
    let tool = |t: &str| format!("{P}{t}");
    let no = x.gate.stop(1, &tool("browser_batch"), &batch, "").unwrap().alone(&tool("browser_batch"));
    assert!(no.say == ALONE && no.by_hand.is_empty());
    let no = x.gate.stop(1, &tool("computer"), &click, "").unwrap().alone(&tool("computer"));
    assert!(!no.by_hand.is_empty());
    // 허락하면 눌리므로 그 전에 본 이름은 버린다
    x.gate.asked(1, &click);
    assert!(how(&x.press("ref_1")) && x.say().is_none());
}
