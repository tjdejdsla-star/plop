//! 말로 더하고 빼기: "블로그 멈추면 알려 줘", "localhost:8711 꺼지면 알려줘", "블로그 그만 지켜봐".
use super::found::{self, Program};
use super::{server, sources};
use crate::prelude::*;
use crate::threads::text::rx;

rx!(
    ADD,
    r"(멈추면|멈췄을\s*때|멈춰\s*있으면|꺼지면|꺼졌을\s*때|죽으면|죽었을\s*때|다운\s*되면|응답\s*(이\s*)?없으면|안\s*열리면|내려가면|끊기면|터지면)\s*(나한테\s*|나에게\s*|바로\s*|꼭\s*)?(알려|말해|물어|깨워|챙겨|알림)"
);
rx!(KEEP, r"(지켜\s*봐|감시해|살펴\s*봐\s*줘)");
rx!(STOP, r"(그만\s*지켜|지켜보지\s*(마|말)|안\s*지켜\s*봐도|감시\s*(그만|하지\s*마)|지켜보기\s*(에서\s*)?(빼|꺼|지워))");
// 여기서 말이 끝나야 한다: "꺼지면 알려 주는 앱 만들어 줘"는 지켜봐 달라는 말이 아니다
rx!(END, r"^\s*(?:해|봐)?\s*(?:줘|주세요|줄래|주라|마|말아\s*줘)?(?:요)?[\s.!~?？]*$");
rx!(URL, r"(?i)https?://[^\s,]+|(?:localhost|127\.0\.0\.1)\s*:\s*\d{2,5}|(\d{2,5})\s*번?\s*포트|포트\s*(\d{2,5})");
rx!(PLOP, r"(?i)(plop|플롭)\s*(아|야)?[,\s]*");
rx!(MY, r"(^|\s)(내|우리|그|저|이)\s+");
rx!(KIND_JOSA, r"\s*(서버|사이트|앱|서비스|프로그램)?\s*(이|가|은|는|을|를|도)?\s*$");
rx!(KIND, r"\s*(서버|사이트|앱|서비스|프로그램)\s*$");
rx!(NAMES_KIND, r"서버|사이트|앱|서비스|프로그램|포트");
rx!(GAP, r"[\s_.-]+");

/// 알아듣고 한 것.
pub struct Done {
    pub say: String,
    /// add, remove, have(이미 지켜봄), ask(되물음)
    pub did: &'static str,
    pub item: Value,
}

/// 말한 곳.
#[derive(Clone, Copy)]
pub struct From {
    /// 이 PC 밖의 주소도 더하나. 폰과 다른 앱의 말도 오는 작성칸에서는 더하지 않는다
    pub outside: bool,
    /// 대화 AI 가 읽을 수 있나. 그러면 정말 있는 서버를 말했을 때만 잡는다("세탁기 멈추면 알려 줘"는 AI 가 읽는다)
    pub ai: bool,
}

/// 작성칸에 쓴 말이 지켜보기를 더하거나 빼는 말이면 바로 한다.
pub fn at_once(app: &A, text: &str, by_ai: bool) -> Option<Done> {
    hear(app, text, From { outside: false, ai: by_ai })
}

/// 지켜보기 화면 아래 칸의 말. "블로그"만 써도 더하기로 읽는다.
pub fn at_page(app: &A, text: &str) -> Option<Done> {
    let from = From { outside: true, ai: false };
    let clear = |t: &str| [&*ADD, &*KEEP, &*STOP].iter().any(|re| re.is_match(t));
    hear(app, text, from).or_else(|| if clear(text) { None } else { hear(app, &format!("{text} 멈추면 알려 줘"), from) })
}

pub(super) fn hear(app: &A, text: &str, from: From) -> Option<Done> {
    let t = one_line(text);
    if t.is_empty() || t.chars().count() > 200 || text.trim().contains('\n') {
        return None;
    }
    let stop = STOP.find(&t);
    let hit = stop.or_else(|| ADD.find(&t)).or_else(|| KEEP.find(&t))?;
    if from.ai && !END.is_match(&t[hit.end()..]) {
        return None;
    }
    let name = name_in(&t[..hit.start()]);
    if stop.is_some() {
        return remove(app, &name, from);
    }
    let then = if sources::read(&app.store, "server").run { "바로 맡길게요" } else { "먼저 물어볼게요" };
    let mut url = url_in(&t);
    if url.is_none() && !name.is_empty() {
        if let Some(it) = server::list(&app.store).into_iter().find(|x| from.same(&name, &x.label) || from.same(&name, &x.id)) {
            let _ = server::turn_on(app);
            let say = format!("{} 서버는 이미 지켜보고 있어요. 1분 넘게 응답이 없으면 {then}.", it.label);
            return Some(Done { say, did: "have", item: json!({"id": it.id, "label": it.label}) });
        }
        match &running(app, &t, &name, from)[..] {
            [one] => url = Some(one.url()),
            [] => {}
            _ if from.ai => {}
            many => return Some(which(&name, many)),
        }
    }
    let Some(url) = url else {
        // "이 일 지켜봐 줘"처럼 뜻이 약하면 평소처럼 넘긴다
        return (ADD.is_match(&t) && !from.ai).then(|| not_found(&name));
    };
    if !from.outside && !found::is_local(&url) {
        return Some(ask(pc!("이 PC 밖 주소는 자동화 > 지켜보기 > 서버가 멈추면 아래 칸에서 더해 주세요.").into()));
    }
    Some(match server::add(app, &name, &url, None) {
        Err(e) => ask(e.msg),
        Ok(it) if it["new"] == false => Done { say: format!("{} 서버는 이미 지켜보고 있어요.", st(&it["label"])), did: "have", item: it },
        Ok(it) => Done { say: format!("{} 서버를 지켜볼게요. 1분 넘게 응답이 없으면 {then}.", st(&it["label"])), did: "add", item: it },
    })
}

fn ask(say: String) -> Done {
    Done { say, did: "ask", item: Value::Null }
}

fn remove(app: &A, name: &str, from: From) -> Option<Done> {
    let it = server::list(&app.store).into_iter().find(|x| from.same(name, &x.label) || from.same(name, &x.id))?;
    let gone = server::remove(app, &it.id)?;
    Some(Done { say: format!("{} 서버는 이제 지켜보지 않아요.", it.label), did: "remove", item: gone })
}

/// 이 PC 에서 도는 것 가운데 그 이름. 찾는 데 시간이 들어, AI 가 읽을 수 있으면 "이 일 지켜봐 줘"처럼 뜻이 약한 말에는 찾지 않는다.
fn running(app: &A, text: &str, name: &str, from: From) -> Vec<Program> {
    if from.ai && !NAMES_KIND.is_match(text) && !ADD.is_match(text) {
        return vec![];
    }
    found::list(app, false).into_iter().filter(|p| from.same(name, &p.label) || from.same(name, &p.name)).collect()
}

fn which(name: &str, many: &[Program]) -> Done {
    let ports: Vec<String> = many.iter().take(4).map(|p| format!("포트 {}", p.port)).collect();
    ask(format!("{name} 같은 서버가 {}개 있어요({}). 주소를 함께 말해 주세요.", many.len(), ports.join(", ")))
}

fn not_found(name: &str) -> Done {
    let (that, example) = if name.is_empty() { ("그", "블로그") } else { (name, name) };
    ask(format!("{that} 서버를 이 {} 에서 찾지 못했어요. \"{example} http://주소 멈추면 알려 줘\"처럼 주소를 함께 말해 주세요.", pc!("PC")))
}

/// 앞말에서 서버 이름만: "plop, 내 블로그 서버가" → 블로그
fn name_in(before: &str) -> String {
    let t = URL.replace_all(before, " ");
    let t = PLOP.replace_all(&t, " ");
    let t = MY.replace_all(&t, " ");
    let t = KIND_JOSA.replace(t.trim(), "");
    let t = one_line(&KIND.replace(&t, ""));
    let from = t.chars().count().saturating_sub(30);
    t.chars().skip(from).collect()
}

fn url_in(text: &str) -> Option<String> {
    let c = URL.captures(text)?;
    if let Some(port) = c.get(1).or(c.get(2)) {
        return Some(format!("http://127.0.0.1:{}", port.as_str()));
    }
    let u: String = c[0].split_whitespace().collect();
    Some(if u.to_lowercase().starts_with("http") { u } else { format!("http://{u}") })
}

impl From {
    /// 말한 이름이 그 이름인가. AI 가 읽을 수 있으면 더 까다롭게: "블로그 방문자 수"는 "블로그"가 아니다.
    fn same(self, said: &str, name: &str) -> bool {
        alike(said, name, !self.ai)
    }
}

/// 띄어쓰기와 이음표를 빼고 같은 이름인가. 앞의 것이 뒤의 것에 들어 있어도 같고, within 이면 거꾸로도 같다.
pub(super) fn alike(a: &str, b: &str, within: bool) -> bool {
    let key = |s: &str| GAP.replace_all(&s.to_lowercase(), "").into_owned();
    let (a, b) = (key(a), key(b));
    let long = |s: &str, n| s.chars().count() >= n;
    !a.is_empty() && !b.is_empty() && (a == b || (long(&a, 2) && b.contains(&a)) || (within && long(&b, 3) && a.contains(&b)))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_name_loses_its_josa_and_kind() {
        assert_eq!(name_in("plop, 내 블로그 서버가 "), "블로그");
        assert_eq!(name_in("Diary "), "Diary");
        assert_eq!(name_in("가게 http://shop.example.com "), "가게");
        assert_eq!(name_in("9100번 포트 "), "");
    }

    #[test]
    fn an_address_is_read_in_many_shapes() {
        let url = |t| url_in(t).unwrap_or_default();
        assert_eq!(url("9100번 포트 꺼지면"), "http://127.0.0.1:9100");
        assert_eq!(url("localhost : 8711 꺼지면"), "http://localhost:8711");
        assert_eq!(url("https://a.kr/x 꺼지면"), "https://a.kr/x");
        assert_eq!(url("블로그 꺼지면"), "");
    }

    #[test]
    fn a_wish_for_an_app_is_not_a_wish_to_watch() {
        let ends = |t: &str| END.is_match(&t[ADD.find(t).unwrap().end()..]);
        assert!(ends("블로그 꺼지면 알려 줘") && ends("블로그 꺼지면 알려줘요!"));
        assert!(!ends("서버 꺼지면 알려 주는 앱 만들어 줘"));
    }
}
