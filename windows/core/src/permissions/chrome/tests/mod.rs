//! 브라우저는 쓰지 않는다. 도구가 돌려주는 글은 실제 꼴을 본떠 지어냈다.
use super::{Gate, No, HOW, LEFT};
use serde_json::{json, Value};
use std::cell::Cell;

mod own;
mod pages;
mod roads;
mod talks;

const P: &str = "mcp__claude-in-chrome__";
const SHOP: &str = "https://shop.example.test/item/3";
const PAYS: &str = "https://shop.example.test/checkout";

pub fn tabs(url: &str) -> String {
    format!("\n\nTab Context:\n- Executed on tabId: 7\n- Available tabs:\n  • tabId 7: \"가게 (새 창)\" (\"{url}\")")
}

/// 일 하나와 탭 하나. see 로 찾은 것을 알려 주고 press 로 눌러 본다.
pub struct Page {
    pub gate: Gate,
    url: String,
    k: Cell<u32>,
}

pub fn at(url: &str) -> Page {
    Page { gate: Gate::default(), url: url.into(), k: Cell::new(0) }
}

pub fn cart() -> Page {
    at("https://shop.example.test/cart")
}

fn with_tab(input: Value) -> Value {
    let mut i = input;
    i["tabId"] = json!(7);
    i
}

impl Page {
    fn seen(self, tool: &str, lines: &[&str], failed: bool) -> Page {
        self.look(tool, lines, failed);
        self
    }

    pub fn look(&self, tool: &str, lines: &[&str], failed: bool) {
        self.k.set(self.k.get() + 1);
        let id = format!("c{}", self.k.get());
        self.gate.called(1, &id, &format!("{P}{tool}"), &with_tab(json!({"query": "x"})));
        self.gate.result(1, &id, &(lines.join("\n") + &tabs(&self.url)), failed);
    }

    /// find 로 찾은 것
    pub fn see(self, line: &str) -> Page {
        self.seen("find", &line.split('\n').collect::<Vec<_>>(), false)
    }

    /// read_page 로 읽은 것
    pub fn read(self, line: &str) -> Page {
        self.seen("read_page", &line.split('\n').collect::<Vec<_>>(), false)
    }

    /// 다른 주소로 바뀌었다
    pub fn moved(mut self, url: &str) -> Page {
        self.url = url.into();
        self.see("없음")
    }

    pub fn act(&self, tool: &str, input: Value) -> Option<No> {
        self.gate.stop(1, &format!("{P}{tool}"), &with_tab(input), "")
    }

    pub fn press(&self, r: &str) -> Option<No> {
        self.press_saying(r, "")
    }

    pub fn press_saying(&self, r: &str, said: &str) -> Option<No> {
        self.act("computer", json!({"action": "left_click", "ref": r, "action_summary": said}))
    }

    pub fn fill(&self, r: &str, value: &str) -> Option<No> {
        self.act("form_input", json!({"ref": r, "value": value}))
    }

    pub fn typed(&self, text: &str) -> Option<No> {
        self.act("computer", json!({"action": "type", "text": text}))
    }

    pub fn key(&self, text: &str) -> Option<No> {
        self.act("computer", json!({"action": "key", "text": text}))
    }

    pub fn go(&self, url: &str) -> Option<No> {
        self.act("navigate", json!({"url": url}))
    }

    pub fn js(&self, text: &str) -> Option<No> {
        self.act("javascript_tool", json!({"action": "javascript_exec", "text": text}))
    }

    /// 부르고, 묻고, 답이 온 차례까지
    pub fn whole(&self, id: &str, tool: &str, input: Value, got: &str, failed: bool) -> Option<No> {
        self.begin(id, tool, &input);
        let no = self.ask(id, tool, &input);
        self.end(id, got, failed);
        no
    }

    pub fn begin(&self, id: &str, tool: &str, input: &Value) {
        self.gate.called(1, id, &format!("{P}{tool}"), &with_tab(input.clone()));
    }

    pub fn ask(&self, id: &str, tool: &str, input: &Value) -> Option<No> {
        self.gate.stop(1, &format!("{P}{tool}"), &with_tab(input.clone()), id)
    }

    pub fn end(&self, id: &str, got: &str, failed: bool) {
        self.gate.result(1, id, got, failed);
    }

    /// 말 쓰는 칸에 있는 말. None 은 모름
    pub fn say(&self) -> Option<String> {
        self.gate.with(1, |j| j.tabs["7"].say.clone())
    }
}

/// 사용자 몫으로 남겼나.
pub fn mine(no: &Option<No>) -> bool {
    no.as_ref().is_some_and(|n| n.note == LEFT && !n.by_hand.is_empty())
}

/// 다시 찾게 했나.
pub fn how(no: &Option<No>) -> bool {
    no.as_ref().is_some_and(|n| n.note == HOW && n.by_hand.is_empty())
}

pub fn button(url: &str, name: &str) -> Page {
    at(url).see(&format!("ref_1 button \"{name}\""))
}

pub fn textbox(url: &str, name: &str) -> Page {
    at(url).see(&format!("ref_1 textbox \"{name}\""))
}

/// 표의 이름 가운데 그렇지 않은 것들이 없어야 한다.
pub fn all(names: &[&str], ok: impl Fn(&str) -> bool) {
    let odd: Vec<_> = names.iter().filter(|n| !ok(n)).collect();
    assert!(odd.is_empty(), "{odd:?}");
}
