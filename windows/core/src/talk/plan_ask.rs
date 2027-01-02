//! 나누는 AI 에게 건넬 글을 만든다(server/worker.py _plan_build_prompt). 지시문 plan.md 에 이 글과 이어진 것만 추려 싣는다.
use super::{marks, ATT_MARK};
use crate::prelude::*;
use crate::threads::text::rx;
use crate::{prompts, rules, threads};
use std::collections::HashSet;

rx!(SLOT, r"\{[a-z_]+\}");

const NONE: &str = "  (없음)";
/// 끝난 지 이만큼 안 된 일까지 "앞 일"로 본다.
const DONE_FOR: f64 = 6.0 * 3600.0;
const TALK_FOR: f64 = 90.0 * 60.0;
const EARLIER: usize = 8;

const HANDED: (&str, &str) = (
    "\n\n[받은 글을 앞 대화까지 읽고 맡기기로 한 일]\n",
    "\n(맡을 일은 이 줄들뿐이다. 차례대로 줄마다 일 하나로 적고, 한 줄에 따로 끝낼 일이 여럿 들었을 때만 더 나눈다. 받은 글의 다른 말은 이미 답했거나 사정이다. \
     조건과 자료는 받은 글과 최근 대화에서 빠짐없이 가져온다. raw 는 받은 글에서 그 일을 말한 부분이고, 그 부분만 읽어서 무엇을 하라는 말인지 알 수 없으면 그 줄을 그대로 적는다.)",
);

fn shorten_links(guide: &mut String, start: &str, end: &str, brief: &str) {
    if let (Some(a), Some(b)) = (guide.find(&format!("\n{start}")), guide.find(&format!("\n{end}"))) {
        if a < b {
            guide.replace_range(a + 1..b, brief);
        }
    }
}

/// (건넬 글, 이 글이 가리킬 수 있는 앞 일 번호들).
pub(super) fn build(s: &Store, entry: &Row) -> (String, Vec<i64>) {
    let text = entry.s("text");
    let body = text.split(ATT_MARK).next().unwrap_or("");
    let handed: Vec<&str> = entry.s("sense").lines().filter(|l| !l.trim().is_empty()).collect();
    let about = format!("{}\n{body}", handed.join("\n"));
    let earlier = earlier(s, entry.i("id"), &about);
    let or_none = |t: String| if t.trim().is_empty() { NONE.to_string() } else { t };
    let mut guide = prompts::read("plan.md");
    if !truthy(&conf::get()["lean_prompt"]["off"]) && !conf::data().join("prompts/plan.md").exists() {
        // 구체적인 앞 일 번호를 줄 수 없을 때만 해당 분기를 덜어 낸다.
        // 원문과 설정으로 바꾼 지시문은 편집하지 않는다.
        if earlier.is_empty() {
            shorten_links(
                &mut guide,
                "- amends:",
                "- order:",
                "- 앞서 받은 일 번호가 없다. amends와 after는 null, redo·same·correct는 false, overlaps·parallel은 생략한다.",
            );
        } else if earlier.iter().all(|j| j.s("status") == "done") {
            shorten_links(&mut guide, "- after:", "- redo:", "- 앞 일은 이미 끝났다. after는 null, overlaps·parallel은 생략한다.");
        }
    }
    let slots = [
        ("{cats}", rules::cat_names().join(", ")),
        ("{projects}", or_none(threads::known(s))),
        ("{lines}", or_none(threads::place::lines_text(s, &project_said(body)))),
        ("{moves}", or_none(threads::place::moves_text(s))),
        ("{recent}", or_none(earlier.iter().map(line).collect::<Vec<_>>().join("\n"))),
        ("{talk}", or_none(talk(s, entry))),
        ("{text}", format!("{body}{}", attached(text))),
    ];
    // 한 번만 채운다. 예전 대화에 나온 {text}나 {recent}에 새 요청을 다시 넣지 않는다.
    let mut p = SLOT
        .replace_all(&guide, |m: &regex::Captures<'_>| {
            slots.iter().find(|(name, _)| *name == &m[0]).map(|(_, v)| v.clone()).unwrap_or_else(|| m[0].to_string())
        })
        .into_owned();
    if !handed.is_empty() {
        let list: Vec<String> = handed.iter().map(|l| format!("- {l}")).collect();
        p = format!("{}{}{}{}", p.trim_end(), HANDED.0, list.join("\n"), HANDED.1);
    }
    (p, earlier.iter().map(|r| r.i("id")).collect())
}

/// 뒤 글이 고칠 수 있는 앞 일: 아직 하거나 기다리는 일, 시안을 아직 고르지 않은 일, 최근 끝낸 일. 끝난 일이 많으면 낱말이 겹치는 것부터.
fn earlier(s: &Store, entry: i64, about: &str) -> Vec<Row> {
    let rows = s.q(
        "SELECT id,title,body,raw,status,topic, id IN (SELECT job_id FROM mine WHERE title=? AND status='open' AND job_id>0) AS picks
           FROM jobs WHERE IFNULL(entry_id,-1)<? AND IFNULL(kind,'') IN ('','project') AND parent IS NULL
           AND NOT EXISTS (SELECT 1 FROM entries e WHERE e.id=jobs.entry_id AND e.src='room')
           AND NOT EXISTS (SELECT 1 FROM thread_items i JOIN threads t ON t.id=i.thread WHERE i.kind='job' AND i.ref=jobs.id AND t.state='hidden')
           AND (status IN ('planning','queued','running') OR (status='done' AND (finished>? OR picks)))
           ORDER BY status='done', picks DESC, id DESC LIMIT (SELECT 25 + COUNT(*) FROM jobs WHERE status IN ('planning','queued','running'))",
        (crate::drafts::PICK_TITLE, entry, now() - DONE_FOR),
    );
    if rows.len() <= EARLIER {
        return rows;
    }
    let words: HashSet<String> = about.split(|c: char| !c.is_alphanumeric()).filter(|w| w.chars().count() >= 2).map(str::to_lowercase).collect();
    let score = |r: &Row| {
        let all = format!("{} {} {}", r.s("title"), r.s("topic"), r.s("body")).to_lowercase();
        std::cmp::Reverse(words.iter().filter(|w| all.contains(w.as_str())).count())
    };
    let (mut live, mut over): (Vec<Row>, Vec<Row>) = rows.into_iter().partition(|r| r.s("status") != "done");
    live.sort_by_key(score);
    over.sort_by_key(|r| (score(r), !r.b("picks")));
    over.truncate(EARLIER.saturating_sub(live.len()).max(EARLIER / 2));
    live.extend(over);
    live
}

fn line(r: &Row) -> String {
    let state = match r.s("status") {
        "planning" => "받음",
        "queued" => "기다림",
        "running" => "하는 중",
        _ if r.b("picks") => "끝남, 시안 고르기 전",
        _ => "끝남",
    };
    let topic = r.os("topic").map(|t| format!(" · {t}")).unwrap_or_default();
    let body = r.os("body").unwrap_or(r.s("raw")).split(ATT_MARK).next().unwrap_or("");
    format!("  #{} [{state}{topic}] {}: {}", r.i("id"), r.s("title"), head(&one_line(body), 160))
}

/// 글이 이름을 댄 프로젝트. 그 스레드들을 먼저 보인다.
fn project_said(body: &str) -> String {
    rules::tag_name(rules::strip_tag(body.trim_end()).1)
}

/// 이 글 바로 앞에 나눈 대화 네 줄. 이어지는 말인지는 AI 가 읽고 안다.
fn talk(s: &Store, entry: &Row) -> String {
    let at = entry.of("created").unwrap_or_else(now);
    let said = flat(entry.s("text"));
    let own = |t: &str| t == said || (t.chars().count() > 20 && said.contains(t)) || (said.chars().count() > 20 && t.contains(&said));
    let mut mine = HashSet::new();
    let mut out = vec![];
    let mut rows = s.q("SELECT id,role,text,at,extra FROM talk WHERE at<=? AND at>=? ORDER BY id DESC LIMIT 8", (at + 5.0, at - TALK_FOR));
    rows.reverse();
    for r in rows {
        let t = flat(r.s("text"));
        let me = r.s("role") == "me";
        if me && own(&t) {
            mine.insert(r.i("id"));
            continue;
        }
        let answered = !me && r.json("extra")["reply_to"].as_i64().is_some_and(|m| mine.contains(&m));
        // 접수했다는 말은 알려 주는 것이 없다
        if t.is_empty() || (!me && t.starts_with("일로 맡겼어요 · ")) || (answered && marks::is_ack(&t)) {
            continue;
        }
        let who = match (me, answered) {
            (true, _) => "사용자",
            (_, true) => "플롭(이 글에 한 답)",
            _ => "플롭",
        };
        out.push(format!("  {} {who}: {}", hm(r.f("at")), head(&t, 400)));
    }
    out[out.len().saturating_sub(4)..].join("\n")
}

/// 견주려고 다듬은 글: 붙은 것과 끝의 프로젝트 표시를 떼고 빈칸을 하나로.
fn flat(text: &str) -> String {
    one_line(rules::strip_tag(text.split(ATT_MARK).next().unwrap_or("").trim()).0)
}

/// 나누는 AI 는 첨부를 열어 보지 않지만, 무엇이 붙었는지는 알아야 "사진 내용"이 무엇인지 안다.
fn attached(text: &str) -> String {
    let Some((_, att)) = text.split_once(ATT_MARK) else { return String::new() };
    let count = |k: &str| att.lines().filter(|l| l.starts_with(&format!("- {k}"))).count();
    let got: Vec<String> = ["사진", "음성", "영상", "문서"].iter().map(|k| (k, count(k))).filter(|(_, n)| *n > 0).map(|(k, n)| format!("{k} {n}개")).collect();
    let names: Vec<&str> = att.lines().filter_map(|l| l.strip_prefix("  보낸 이름: ")).take(10).collect();
    let named = if names.is_empty() { String::new() } else { format!(" ({})", names.join(", ")) };
    format!("\n\n[붙은 것] {}{named}{}", if got.is_empty() { "파일".into() } else { got.join(", ") }, captured(att))
}

/// 세로로 긴 휴대폰 화면 비율이면 화면을 찍은 것이다. 무엇을 말하려고 붙였는지 가늠하게 알려 준다.
fn captured(att: &str) -> String {
    let photos: Vec<&str> = att.lines().filter_map(|l| l.strip_prefix("- 사진: ")).collect();
    let tall = |p: &&&str| image::image_dimensions(p.trim()).is_ok_and(|(w, h)| h * 10 > w * 19);
    match photos.iter().filter(tall).count() {
        0 => String::new(),
        n if n < photos.len() => format!(" (그중 {n}개는 화면 캡처)"),
        _ => " (화면 캡처)".into(),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::store::memory_store;

    #[test]
    fn the_planner_only_reads_applicable_dependencies_and_never_expands_prior_text() {
        crate::temp::data("plan-deps");
        let s = memory_store();
        s.add_talk("me", "서식에는 {text}를 그대로 써 줘", true, json!({}));
        let request = "전시회 팸플릿을 만들자";
        let id = s.add_entry(request, "hub", None);
        let entry = s.entry(id).unwrap();
        let read = || {
            let p = build(&s, &entry).0;
            assert!(p.contains("서식에는 {text}를 그대로 써 줘"));
            assert_eq!(p.matches(request).count(), 1);
            for keep in ["- checks:", "- risk:", "- missions:", "- order:", "- say:", "\"amends\":null"] {
                assert!(p.contains(keep), "{keep}");
            }
            p
        };
        let first = read();
        assert!(!first.contains("- amends:") && !first.contains("- after:"));
        conf::patch("lean_prompt", json!({"off":true})).unwrap();
        let full = read();
        assert!(full.contains("- amends:") && full.contains("- after:"));
        assert!(full.chars().count() > first.chars().count() + 2000);
        conf::patch("lean_prompt", json!({"off":false})).unwrap();
        let j =
            s.add_job(crate::store::NewJob {
                entry: Some(0), title: "안내".into(), raw: "앞 글 {text}".into(), status: "done".into(), ..Default::default()
            });
        s.update_job(j, json!({"finished":now()}));
        let done = read();
        assert!(done.contains("앞 글 {text}") && done.contains("- amends:") && done.contains("- redo:") && !done.contains("- after:"));
        s.update_job(j, json!({"status":"running"}));
        let busy = read();
        assert!(busy.contains("- after:") && busy.contains("- overlaps:") && busy.contains("- parallel:"));
        eprintln!(
            "@PLAN empty={} full={} previous_done={} running={}",
            first.chars().count(),
            full.chars().count(),
            done.chars().count(),
            busy.chars().count()
        );
    }

    #[test]
    fn the_plan_gets_the_words_and_what_came_before() {
        let s = memory_store();
        let old = s.add_job(crate::store::NewJob {
            entry: Some(0),
            title: "표지 만들기".into(),
            raw: "표지 만들어 줘".into(),
            status: "queued".into(),
            ..Default::default()
        });
        s.add_talk("me", "표지는 파란색이 좋아", true, json!({}));
        let me = s.add_talk("me", "그걸로 다시 해 줘", true, json!({}));
        s.add_talk("hub", "네, 다시 할게요.", true, json!({"reply_to": me}));
        let e = s.add_entry(&format!("그걸로 다시 해 줘{ATT_MARK}- 사진: C:\\a.png"), "hub", Some("표지를 파란색으로 다시 만들기"));
        let (p, ids) = build(&s, &s.entry(e).unwrap());
        assert_eq!(ids, [old]);
        assert!(p.contains(&format!("#{old} [기다림] 표지 만들기: 표지 만들어 줘")), "{p}");
        assert!(p.contains("사용자: 표지는 파란색이 좋아") && !p.contains("플롭(이 글에 한 답): 네, 다시"));
        assert!(p.contains("[붙은 것] 사진 1개") && p.contains("- 표지를 파란색으로 다시 만들기\n(맡을 일은"));
        for slot in ["{cats}", "{projects}", "{lines}", "{moves}", "{recent}", "{talk}", "{text}"] {
            assert!(!p.contains(slot), "{slot}");
        }
    }

    #[test]
    fn work_still_going_is_never_dropped_from_the_list() {
        let s = memory_store();
        let add = |title: &str, status: &str| {
            let new = crate::store::NewJob { entry: Some(0), title: title.into(), raw: title.into(), status: status.into(), ..Default::default() };
            let id = s.add_job(new);
            s.update_job_quiet(id, json!({"finished": now()}));
            id
        };
        let live: Vec<i64> = (0..48).map(|n| add(&format!("일 {n}"), "running")).collect();
        for _ in 0..30 {
            add("표지 만들기", "done");
        }
        let ids: Vec<i64> = earlier(&s, 1, "표지 만들기").iter().map(|r| r.i("id")).collect();
        assert!(live.iter().all(|id| ids.contains(id)), "{ids:?}");
        assert_eq!(ids.len(), live.len() + EARLIER / 2, "끝난 일은 몇 개만 보인다");
    }

    #[test]
    fn private_and_hidden_jobs_are_not_offered_for_overlap() {
        let s = memory_store();
        let add = |src| {
            let entry = Some(s.add_entry("표지", src, None));
            s.add_job(crate::store::NewJob { entry, title: "표지".into(), status: "queued".into(), ..Default::default() })
        };
        add("room");
        let thread = threads::open(&s, None, "숨긴 일");
        threads::attach(&s, "job", add("hub"), thread);
        s.x("UPDATE threads SET state='hidden' WHERE id=?", [thread]);
        let visible = add("hub");
        let e = s.add_entry("표지 글자", "hub", None);
        let (prompt, ids) = build(&s, &s.entry(e).unwrap());
        assert_eq!(ids, [visible]);
        assert!(prompt.contains("\"overlaps\":"));
    }
}
