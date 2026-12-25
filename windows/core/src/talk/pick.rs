//! 인터넷에서 찾은 사진을 붙이기 전에 직접 보고 고르기(server/photopick.py). 검색은 이름만 맞춰 주어 엉뚱한 것이 섞여 있다.
//! 후보를 번호 달린 한 장으로 모아 그림을 볼 수 있는 가벼운 AI 에게 한 번 보여 준다. 볼 수 없으면 None: 부른 쪽은 사진을 붙이지 않는다.
use super::session::KEEP;
use super::{doing, sheet};
use crate::engines::{self, Req, Role};
use crate::prelude::*;
use crate::prompts;
use crate::reading::photos::Group;
use crate::result::files;
use crate::route::{self, cards::Ai};
use crate::talk::ATT_MARK;
use crate::threads::find;
use regex::Regex;
use std::collections::HashSet;
use std::path::{Path, PathBuf};
use std::sync::LazyLock;
use std::time::Duration;

/// 대상의 이름표
const MARKS: [&str; 6] = ["가", "나", "다", "라", "마", "바"];
/// AI 하나를 기다리는 시간
const WAIT: Duration = Duration::from_secs(25);

/// 답 하나에 붙일 사진을 고르는 자리.
pub(super) struct Pick<'a> {
    pub app: &'a A,
    pub reply: i64,
    pub said: &'a str,
    pub answer: &'a str,
}

impl Pick<'_> {
    /// 대상마다 고른 후보의 차례. 볼 수 없었으면 None.
    pub fn choose(&self, groups: &[Group]) -> Option<Vec<Vec<usize>>> {
        let groups = &groups[..groups.len().min(MARKS.len())];
        let pics: Vec<&Path> = groups.iter().flat_map(|g| &g.rows).map(|p| p.path.as_path()).collect();
        if pics.is_empty() {
            return Some(vec![vec![]; groups.len()]);
        }
        doing::tell(self.app, self.reply, "photo", "사진 고르는 중");
        let room = Room::new("pick").ok()?;
        let all = room.0.join("후보.jpg");
        sheet::collect(&pics, &all)?;
        let req = Req { cwd: room.0.clone(), limit: WAIT, light: true, pics: vec![all], ..Req::new(Role::Plan, self.order(groups)) };
        let able = route::small(self.app, Role::Talk).into_iter().filter(|(e, m)| !route::is_local(e) && Ai::of(e).card(m).see == Some(true));
        able.take(2).find_map(|(e, model)| {
            let out = engines::quiet(self.app, e.as_ref(), &Req { model, ..req.clone() });
            read(&out.text, groups).filter(|_| out.ok())
        })
    }

    /// 묻는 글: 고르는 법, 사용자가 한 말, 사진을 붙일 답, 대상과 후보의 제목.
    fn order(&self, groups: &[Group]) -> String {
        let (seen, mut told) = self.before();
        told.push(self.said.into());
        let mut said: Vec<String> = vec![];
        for t in &told[told.len().saturating_sub(6)..] {
            let t = head(t.split(ATT_MARK).next().unwrap_or("").trim(), 300);
            if !t.is_empty() && !said.contains(&t) {
                said.push(t);
            }
        }
        let (mut rows, mut n) = (vec![], 0);
        for (mark, g) in MARKS.iter().zip(groups) {
            rows.push(format!("{mark}: {} ({}장까지)", g.name, g.most));
            for p in &g.rows {
                n += 1;
                let again = if files::real(&p.path).is_some_and(|at| seen.contains(&at)) { " [앞에서 보여 준 사진]" } else { "" };
                rows.push(format!("  {n}. {}{again}", if p.title.is_empty() { "제목 없음" } else { &p.title }));
            }
        }
        format!(
            "{}\n\n사용자가 한 말(뒤가 이번 말):\n<<<\n{}\n>>>\n\n사진을 붙일 답:\n<<<\n{}\n>>>\n\n대상과 후보:\n{}",
            prompts::read("photopick.md").trim(),
            said.join("\n"),
            head(self.answer, 600),
            rows.join("\n")
        )
    }

    /// 이 대화에서 이미 보여 준 그림들의 진짜 자리와, 사용자가 한 말들(오래된 것부터).
    fn before(&self) -> (HashSet<PathBuf>, Vec<String>) {
        let rows = self.app.store.q("SELECT role, text, extra FROM talk WHERE id<? AND at>? ORDER BY id DESC LIMIT 16", (self.reply, now() - KEEP));
        let shown = |r: &Row| r.json("extra")["media"].as_array().into_iter().flatten().filter_map(|m| find::behind(st(&m["url"]))).collect::<Vec<_>>();
        let said = rows.iter().rev().filter(|r| r.s("role") == "me").map(|r| r.s("text").to_string()).collect();
        (rows.iter().flat_map(shown).collect(), said)
    }
}

/// 대상마다 한 줄인 답("가: 3, 7")에서 고른 차례. 다른 대상의 번호는 버린다. 그런 줄이 하나도 없으면 None.
fn read(text: &str, groups: &[Group]) -> Option<Vec<Vec<usize>>> {
    static LINE: LazyLock<Regex> = LazyLock::new(|| Regex::new(r"(?m)^\W*([가나다라마바])\W*[:：]\s*(.*)$").expect("고정 정규식"));
    static NUMBER: LazyLock<Regex> = LazyLock::new(|| Regex::new(r"[0-9]+").expect("고정 정규식"));
    let lines: Vec<(&str, &str)> = LINE.captures_iter(text).filter_map(|c| Some((c.get(1)?.as_str(), c.get(2)?.as_str()))).collect();
    let mut from = 1;
    let pick = |(mark, g): (&&str, &Group)| {
        let mut got: Vec<usize> = vec![];
        let line = lines.iter().rfind(|(m, _)| m == mark).map_or("", |l| l.1);
        for n in NUMBER.find_iter(line).filter_map(|n| n.as_str().parse::<usize>().ok()?.checked_sub(from)) {
            if n < g.rows.len() && !got.contains(&n) {
                got.push(n);
            }
        }
        from += g.rows.len();
        got.truncate(g.most);
        got
    };
    (!lines.is_empty()).then(|| MARKS.iter().zip(groups).map(pick).collect())
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::reading::photos::tests::group;

    #[test]
    fn answers_are_read_by_the_marks_and_numbers() {
        let two = [group("달새", 4), group("별새", 3)];
        let read = |text: &str| read(text, &two);
        assert_eq!(read("가: 3, 1, 2\n나: 6"), Some(vec![vec![2, 0], vec![1]]), "고른 차례대로, 장수까지만");
        assert_eq!(read("- **가**: 없음\n나 : 없음"), Some(vec![vec![], vec![]]));
        assert_eq!(read("가: 6, 99, 0\n나: 2"), Some(vec![vec![], vec![]]), "다른 대상의 번호는 버린다");
        assert_eq!(read("잘 모르겠어요"), None);
    }

    /// 후보 그림이 정말 있는 대상 둘.
    fn birds(room: &Path) -> [Group; 2] {
        let mut groups = [group("달새", 2), group("별새", 1)];
        for p in groups.iter_mut().flat_map(|g| &mut g.rows) {
            // 같은 자리를 돌아서 적는다: 윈도우의 짧은 이름이나 이어 둔 폴더로 적힌 자리도 같은 그림이다
            p.path = room.join("..").join(room.file_name().unwrap()).join(p.path.file_name().unwrap());
            image::RgbImage::from_pixel(300, 300, image::Rgb([9; 3])).save(&p.path).unwrap();
        }
        groups
    }

    #[test]
    fn the_question_carries_what_was_said_and_what_was_shown() {
        let room = crate::result::files::tests::room();
        let (app, groups) = (&room.app(), birds(&room));
        let shown = find::one(&groups[0].rows[1].path).unwrap()["url"].clone();
        app.store.add_talk("me", "이 사진은 달새가 아닌데?", true, json!({}));
        app.store.add_talk("hub", "달새 사진이에요.", true, json!({"media": [{"url": shown}]}));
        app.store.add_talk("me", "다시 보여줘", true, json!({}));
        let reply = app.store.add_talk("hub", "", false, json!({}));
        let order = Pick { app, reply, said: "다시 보여줘", answer: "달새예요." }.order(&groups);
        assert!(order.contains("<<<\n이 사진은 달새가 아닌데?\n다시 보여줘\n>>>\n\n사진을 붙일 답:\n<<<\n달새예요.\n>>>"), "{order}");
        assert!(order.ends_with("가: 달새 (2장까지)\n  1. 달새 글 0\n  2. 달새 글 1 [앞에서 보여 준 사진]\n나: 별새 (2장까지)\n  3. 별새 글 0"), "{order}");
    }

    #[test]
    #[cfg(unix)]
    fn an_ai_that_can_see_looks_at_one_sheet() {
        use std::os::unix::fs::PermissionsExt;
        let room = crate::result::files::tests::room();
        let (app, groups, eye) = (&room.app(), birds(&room), room.join("눈.py"));
        let script = r#"#!/usr/bin/env python3
import json, sys
parts = json.loads(sys.stdin.readline())["message"]["content"]
seen = [p["type"] for p in parts] == ["image", "text"] and "3. 별새 글 0" in parts[1]["text"]
print(json.dumps({"type": "result", "subtype": "success", "result": "가: 2" + chr(10) + "나: 없음" if seen else "모르겠어요"}))
"#;
        std::fs::write(&eye, script).unwrap();
        std::fs::set_permissions(&eye, std::fs::Permissions::from_mode(0o755)).unwrap();
        let choose = |see: bool| {
            let engine = json!({"type": "claude_code", "bin": eye, "warm": false, "card": {"see": see}});
            conf::save(json!({"engines": {"claude": engine}, "roles": {"talk": [{"engine": "claude", "model": "sonnet"}]}})).unwrap();
            Pick { app, reply: 9, said: "보여 줘", answer: "" }.choose(&groups)
        };
        assert_eq!((choose(true), choose(false)), (Some(vec![vec![1], vec![]]), None));
        let none = Pick { app, reply: 9, said: "", answer: "" }.choose(&[group("달새", 0)]);
        assert_eq!(none, Some(vec![vec![]]), "후보가 없으면 묻지 않는다");
    }
}
