//! 대어 보기: 찾아온 자료를 이 사람이 지금 하는 일의 실제 모습에 대어 보고, 그 이야기로 카드를 채운다.
//! 자료의 글은 plop 이 먼저 옮겨 온다. AI 는 그 글과 이 컴퓨터의 파일만 본다: 남이 쓴 글이 시켜도 본 것을 인터넷으로 내보낼 길이 없게.
use super::know::{self, lines, Know};
use super::{conf, find};
use crate::engines::{self, Auth, Req, Role, Tools, E};
use crate::prelude::*;
use crate::reading::{film, net::Web, page};
use crate::{memo, prompts, route};
use std::time::Duration;

/// 자료에서 옮겨 오는 길이
const BODY: usize = 9000;
const SYSTEM: &str = "너는 plop 의 '자료 대어 보기' 담당이다. 받은 글과 이 컴퓨터의 파일을 읽기만 하고, 확인한 것만 바탕으로 답은 JSON 하나만 쓴다.";
const UNREAD: &str = "(옮겨 오지 못했다. 위의 '찾을 때 적은 내용'만 읽은 것으로 본다)";

/// 자료 하나를 대어 본다 → 카드에 채울 칸들.
pub fn look(app: &A, i: &Value) -> Result<Value, String> {
    let text = brought(&Web::default(), st(&i["url"]));
    if text.is_empty() && !truthy(&i["sum"]) {
        return Err("자료를 열지 못했어요".into());
    }
    let order = prompt(app, i, &text);
    let mut why = "지금 읽어 줄 AI 가 없어요".to_string();
    for (e, p) in seats(app, st(&i["title"])).into_iter().take(3) {
        let req = Req {
            system: SYSTEM.into(),
            model: p.model.clone(),
            effort: if p.effort.is_empty() { "medium".into() } else { p.effort.clone() },
            tools: Tools::Files,
            cwd: conf::work_dir(),
            limit: Duration::from_secs(conf(&app.store).timeout),
            kind: "suggest",
            ..Req::new(Role::Talk, &order)
        };
        let out = engines::quiet(app, e.as_ref(), &req);
        if out.why == engines::STRAYED {
            return Err(out.why); // 그 글이 시킨 것일 수 있어 다른 AI 에게도 주지 않는다
        }
        match heard(&out.text).filter(|_| out.ok()) {
            Some(d) => return Ok(d),
            None => why = format!("{} 가 대어 보지 못했어요: {}", e.label(), head(&one_line(&out.why), 120)),
        }
    }
    Err(why)
}

/// 대화를 맡는 AI 와 같은 차례. 내 컴퓨터의 작은 AI 는 빈말을 적기 쉬워 빼고 묻는다.
fn seats(app: &A, title: &str) -> Vec<(E, route::Pick)> {
    let want = route::Want { text: title.into(), uses: "web".into(), ..Default::default() };
    let all = route::order(app, Role::Talk, &want).into_iter().filter_map(|p| Some((engines::get(&p.engine)?, p)));
    // 더 붙인 AI(acp)는 무슨 도구를 쓰는지 다 알려 주지 않아 지켜볼 수 없다
    all.filter(|(e, _)| e.auth() != Auth::Local && e.kind() != "acp" && engines::resting(app, e.name()).is_none()).collect()
}

/// 그 주소의 글. 영상은 자막까지. 못 읽었으면 빈 글.
fn brought(web: &Web, url: &str) -> String {
    let body = film::script(url).or_else(|| page::long(web, url, BODY).ok().map(|p| [p.title, p.about, p.body].join("\n")));
    head(body.unwrap_or_default().trim(), BODY)
}

pub(super) fn prompt(app: &A, i: &Value, text: &str) -> String {
    let (know, work) = (know::gather(app), know::work(&app.store));
    let field = |k: &str| st(&i[k]).to_string();
    let Know { me, recent, .. } = &know;
    let fills = [
        ("{title}", field("title")),
        ("{url}", field("url")),
        ("{kind}", field("kind")),
        ("{source}", field("source")),
        ("{why}", field("why")),
        ("{sum}", field("sum")),
        ("{me}", lines(&me[..me.len().min(15)])),
        ("{projects}", lines(&work.projects)),
        ("{done}", lines(&work.done)),
        ("{recent}", lines(&recent[..recent.len().min(14)])),
        // 남의 글은 맨 나중에: 그 안의 {칸} 이 채워지지 않게
        ("{text}", if text.is_empty() { UNREAD.into() } else { text.into() }),
    ];
    fills.iter().fold(prompts::read("suggest_fit.md"), |t, (k, v)| t.replace(k, v))
}

pub(super) fn heard(text: &str) -> Option<Value> {
    let d = parse(text.find('{').zip(text.rfind('}')).and_then(|(a, b)| text.get(a..=b)).unwrap_or(""));
    let t = |k: &str, most: usize| plain(&d[k], most);
    let apply = find::step(st(&d["apply"]));
    // 맡길 일이 없으면 그 일에 딸린 칸도 비운다
    let with = |v: String| if apply.is_empty() { String::new() } else { v };
    let out = json!({"title": t("title", 80), "one": t("one", 90), "points": memo::points(&d["points"]), "sum": t("sum", 500), "why": t("why", 300),
        "project": t("project", 40), "place": t("place", 60), "act": with(memo::button(st(&d["act"]))), "gets": with(t("gets", 80)),
        "ask": with(t("ask", 160)), "apply": apply, "more": memo::questions(&d["more"]), "install": t("install", 30),
        "fit": d["fit"].as_i64().unwrap_or(0).clamp(0, 100)});
    ["title", "one", "sum", "points"].iter().all(|k| truthy(&out[*k])).then_some(out)
}
