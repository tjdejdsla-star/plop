//! 인터넷에 내보내도 되는 낱말(server/worker.py 의 _heard·_saw_web·_saw_names): 사람이 말한 것과 대화 AI 가 방금 인터넷에서 찾은 것.
//! 기억이나 이 PC 의 파일, 답에서 온 이름은 내보내지 않는다.
use super::session::KEEP;
use crate::engines::Event;
use crate::prelude::*;
use crate::reading::photos;
use crate::rich;
use parking_lot::Mutex;
use regex::Regex;
use std::collections::{HashSet, VecDeque};
use std::sync::LazyLock;

/// AI 마다 인터넷에서 찾는 도구의 이름
const WEB: [&str; 4] = ["WebSearch", "WebFetch", "search_web", "web_search"];
/// 적어 두는 글의 수와 하나의 길이
const MOST: usize = 60;
const LONG: usize = 20_000;

/// 방금 인터넷에서 찾은 글(때, 글). 켜져 있는 동안만 들고 있는다.
#[derive(Default)]
pub(super) struct Seen(Mutex<VecDeque<(f64, String)>>);

impl Seen {
    pub fn add(&self, text: &str) {
        let mut list = self.0.lock();
        list.retain(|(at, _)| now() - at < KEEP);
        list.truncate(MOST - 1);
        list.push_front((now(), head(text, LONG)));
    }

    /// 이름 가운데 검색어로 내보낼 것. 사람이 요즘 한 말이나 방금 찾은 글에 있는 낱말만 남긴다.
    pub fn subject(&self, s: &Store, said: &str, name: &str) -> Option<String> {
        self.pick(&told(s, said), name)
    }

    /// 인터넷에서 찾은 글에 있는 낱말만 남긴다. 사람이 적어 준 제 일정의 장소는 내보내지 않는다.
    pub fn found(&self, name: &str) -> Option<String> {
        self.pick("", name)
    }

    fn pick(&self, told: &str, name: &str) -> Option<String> {
        let list = self.0.lock();
        let found = list.iter().filter(|(at, _)| now() - at < KEEP).map(|(_, text)| text.as_str());
        let all = std::iter::once(told).chain(found);
        photos::subject(name, &all.flat_map(str::split_whitespace).collect::<String>().to_lowercase())
    }
}

/// 사람이 이번에 한 말(said)과 지난 말 여덟.
fn told(s: &Store, said: &str) -> String {
    let before = s.q("SELECT text FROM talk WHERE role='me' ORDER BY id DESC LIMIT 8", []);
    std::iter::once(said).chain(before.iter().map(|r| r.s("text"))).collect::<Vec<_>>().join("\n")
}

/// 답 하나가 쓴 도구.
#[derive(Default)]
pub(super) struct Tools {
    pub count: i64,
    web: HashSet<String>,
    /// 이 PC 의 것도 읽었다
    here: bool,
}

impl Tools {
    pub fn on(&mut self, ev: &Event, seen: &Seen) {
        match ev {
            Event::Tool { id, name, input } => {
                self.count += 1;
                if WEB.contains(&name.as_str()) {
                    self.web.insert(id.clone());
                    seen.add(&input.as_object().into_iter().flatten().map(|(_, v)| st(v)).collect::<Vec<_>>().join(" "));
                } else {
                    self.here = true;
                }
            }
            Event::ToolEnd { id, ok: true, text } if self.web.contains(id) => seen.add(text),
            _ => {}
        }
    }

    /// 인터넷만 보고 쓴 답인가.
    pub fn only_web(&self) -> bool {
        !self.web.is_empty() && !self.here
    }
}

/// 찾은 글을 돌려주지 않는 웹 도구도 있다(Gemini). 인터넷만 보고 쓴 답이 굵게 적거나 링크를 걸거나 카드에 적은 이름도 찾은 말로 친다.
/// known(기억과 현황)에 있는 낱말과 사람이 한 말은 뺀다. 사람이 적은 제 일정의 장소가 찾은 곳이 되지 않게.
pub(super) fn names(s: &Store, said: &str, answer: &str, known: &str) -> String {
    static NAMES: LazyLock<Regex> = LazyLock::new(|| Regex::new(r"\*\*([^*\n]{1,40})\*\*|\[([^\]\n]{1,40})\]\(https?:").unwrap());
    let known = format!("{known}\n{}", told(s, said)).to_lowercase();
    let known = format!("{}\n{known}", known.split_whitespace().collect::<String>()); // "별빛 병원"이라 말하고 답은 "별빛병원"이기도 하다
    let bold = NAMES.captures_iter(answer).filter_map(|c| c.get(1).or(c.get(2))).map(|m| m.as_str().to_string());
    let all: Vec<String> = bold.chain(rich::names(answer)).collect();
    let words = all.iter().flat_map(|n| n.split_whitespace());
    words.filter(|w| !known.contains(&w.to_lowercase())).collect::<Vec<_>>().join(" ")
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::store::memory_store;

    #[test]
    fn only_words_the_person_said_or_the_web_gave_go_out() {
        let (s, seen) = (memory_store(), Seen::default());
        s.add_talk("me", "판다 알아?", true, json!({}));
        let go = |name: &str| seen.subject(&s, "레서판다 사진 보여 줘", name);
        assert_eq!((go("레서판다"), go("판다 김민수"), go("김민수")), (Some("레서판다".into()), Some("판다".into()), None));
        let mut tools = Tools::default();
        let call = |id: &str, name: &str, q: &str| Event::Tool { id: id.into(), name: name.into(), input: json!({"query": q}) };
        let end = |id: &str, text: &str| Event::ToolEnd { id: id.into(), ok: true, text: text.into() };
        for ev in [call("1", "WebSearch", "산골집 후기"), end("1", "산골집은 들녘집 옆")] {
            tools.on(&ev, &seen);
        }
        assert_eq!(go("산골집: 들녘집! 가족"), Some("산골집 들녘집".into()), "이름에 든 부호와 내보내지 않을 낱말은 뺀다");
        assert!(tools.only_web());
        for ev in [call("2", "view_file", "장부"), end("2", "장부속집")] {
            tools.on(&ev, &seen);
        }
        assert!(go("장부속집").is_none() && !tools.only_web(), "이 PC 에서 읽은 것은 나가지 않는다");
        seen.0.lock().iter_mut().for_each(|x| x.0 -= KEEP + 1.0);
        assert!(go("산골집").is_none(), "오래된 것은 잊는다");
    }

    #[test]
    fn names_already_known_here_are_not_taken_from_an_answer() {
        let answer = "**비밀장소**와 [바다집](https://a.kr), **몰래식당**이 좋아요. **멀리**";
        let s = memory_store();
        assert_eq!(names(&s, "", answer, "- 하는 중: 비밀장소 답사표\n- 단골 가게는 몰래식당"), "바다집 멀리");
        // 같은 답에서 날씨를 찾아봤어도 사람이 적은 제 일정의 장소는 찾은 곳이 되지 않는다
        let said = "내일 3시 별빛 병원, 5시 달마루학원인데 일정 짜 줘";
        let plan = "```일정\n3시 | 별빛병원 | 비 와요 | 별빛병원\n5시 | 달마루학원 | | 달마루학원\n7시 | 구름온실 | 실내라 좋아요 | 구름온실\n```";
        assert_eq!(names(&s, said, plan, ""), "구름온실 구름온실");
        let seen = Seen::default();
        seen.add("구름온실");
        assert_eq!((seen.found("별빛병원"), seen.found("구름온실")), (None, Some("구름온실".into())));
        assert_eq!(seen.subject(&s, said, "별빛병원"), Some("별빛병원".into()), "보여 달라고 한 이름은 그대로 찾는다");
    }
}
