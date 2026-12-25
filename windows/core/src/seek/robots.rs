//! 사이트의 안내(robots.txt)를 지킨다. 안내가 없거나 열리지 않으면 읽어도 되는 것으로 본다.
use crate::reading::link;
use crate::reading::net::{Web, ANY};
use parking_lot::Mutex;
use std::collections::HashMap;
use std::sync::{Arc, OnceLock};
use std::time::Duration;

/// 우리를 가리키는 이름. 사람이 시킨 자리에서 읽는 손이라 이것에 맞춘 안내를 따른다
const NAME: &str = "claude-user";

/// 한 번 부르는 동안 사이트마다 한 번만 물어본다.
#[derive(Default)]
pub struct Guide(Mutex<HashMap<String, Arc<OnceLock<Rules>>>>);

impl Guide {
    pub fn allows(&self, web: &Web, url: &str) -> bool {
        let Some(u) = link::parse(url) else { return false };
        let base = u.origin().ascii_serialization();
        let rules = self.0.lock().entry(base.clone()).or_default().clone();
        let read = || {
            let got = web.within(Duration::from_secs(5)).get(&format!("{base}/robots.txt"), &ANY);
            got.map(|g| Rules::of(&String::from_utf8_lossy(&g.body))).unwrap_or_default()
        };
        let path = u.query().map_or_else(|| u.path().to_string(), |q| format!("{}?{q}", u.path()));
        rules.get_or_init(read).allow(&path)
    }
}

/// (길의 꼴, 열어도 되는가)
#[derive(Debug, Default)]
pub struct Rules(Vec<(String, bool)>);

impl Rules {
    pub fn of(text: &str) -> Rules {
        let (mut ours, mut anyone): (Option<Vec<_>>, Vec<_>) = (None, vec![]);
        let (mut names, mut heading): (Vec<String>, bool) = (vec![], false);
        for line in text.trim_start_matches('\u{feff}').lines() {
            let Some((key, value)) = line.split('#').next().and_then(|l| l.split_once(':')) else { continue };
            let (key, value) = (key.trim().to_lowercase(), value.trim());
            if key == "user-agent" {
                if !heading {
                    names.clear();
                }
                heading = true;
                names.push(value.to_lowercase());
                if names.iter().any(|n| n == NAME) {
                    ours.get_or_insert_default();
                }
                continue;
            }
            heading = false;
            let rule = match key.as_str() {
                "allow" | "disallow" if !value.is_empty() => (value.to_string(), key == "allow"),
                _ => continue,
            };
            if let Some(ours) = ours.as_mut().filter(|_| names.iter().any(|n| n == NAME)) {
                ours.push(rule.clone());
            }
            if names.iter().any(|n| n == "*") {
                anyone.push(rule);
            }
        }
        Rules(ours.unwrap_or(anyone))
    }

    /// 가장 길게 맞는 규칙을 따른다. 길이가 같으면 열어 주는 쪽.
    pub fn allow(&self, path: &str) -> bool {
        let hit = self.0.iter().filter(|(shape, _)| fits(shape, path));
        hit.max_by_key(|(shape, open)| (shape.len(), *open)).is_none_or(|(_, open)| *open)
    }
}

/// `*` 는 아무 글, 끝의 `$` 는 거기서 끝남.
fn fits(shape: &str, path: &str) -> bool {
    let (shape, whole) = shape.strip_suffix('$').map_or((shape, false), |s| (s, true));
    let mut parts = shape.split('*');
    let Some(mut rest) = parts.next().and_then(|first| path.strip_prefix(first)) else { return false };
    let parts: Vec<&str> = parts.collect();
    for (i, part) in parts.iter().enumerate() {
        if whole && i + 1 == parts.len() {
            return rest.ends_with(part);
        }
        let Some(at) = rest.find(part) else { return false };
        rest = &rest[at + part.len()..];
    }
    !whole || rest.is_empty()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_guide_of_a_site_is_followed() {
        let r = Rules::of(
            "User-agent: *\nDisallow: /secret\n\nUser-agent: GPTBot\nUser-agent: Claude-User # us\nDisallow: /noai\nAllow: /noai/open\nDisallow: /*.zip$\n",
        );
        for (path, open) in [("/ok", true), ("/secret", true), ("/noai/1", false), ("/noai/open/1", true), ("/a/b.zip", false), ("/a/b.zip?x=1", true)] {
            assert_eq!(r.allow(path), open, "{path}");
        }
        let r = Rules::of("User-agent: Googlebot\nDisallow: /\n\nUser-agent: *\nDisallow: /a*b\nDisallow:\n");
        assert!(r.allow("/") && r.allow("/ab.html/c") == false && r.allow("/ac"));
        assert!(Rules::default().allow("/x"));
        assert!(Rules::of("<html>없는 쪽</html>").allow("/x"));
    }
}
