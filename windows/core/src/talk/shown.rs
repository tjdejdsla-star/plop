//! 답 아래에 띄울 것(server/mediaout.py, server/worker.py 의 _fetch·_find_mac).
//! 대화 AI 가 `[보여주기] …` 로 적은 파일과 사진을 이 PC 에서 찾아 답에 붙인다. 못 찾거나 못 하는 것은 그렇다고 말한다.
use super::heard::Seen;
use super::{draw, marks};
use crate::prelude::*;
use crate::reading::net::Web;
use crate::reading::photos::{self, Choose};
use crate::result::{files, pics};
use crate::rich;
use crate::threads::find;
use regex::Regex;
use std::path::Path;
use std::sync::LazyLock;

/// 답 하나에 띄우는 파일 수
const MOST: usize = 6;
/// 찾은 것을 보이는 수
const FOUND: usize = 12;
const READY: &str = "바로 확인해 보실 수 있게 준비했어요.";

static LOOK: LazyLock<Regex> = LazyLock::new(|| Regex::new(r"^(?:(?:파일|사진)\s*)?찾기\s*[:：]\s*([^|]*[^|\s])").expect("고정 정규식"));
static WEB: LazyLock<Regex> =
    LazyLock::new(|| Regex::new(r"^(?:웹|인터넷)\s*(?:사진|이미지|그림)\s*[:：]\s*([^|]*[^|\s])\s*(?:\|\s*(\d+)?.*)?$").expect("고정 정규식"));
static NONE: LazyLock<Regex> = LazyLock::new(|| Regex::new(r"^(?:없음|없어요|없습니다|해당 없음|-)?\s*\.?$").expect("고정 정규식"));

/// 사진을 보인다고 말하는 한 문장("네 곳의 사진이에요.")
pub(super) static SHOWS: LazyLock<Regex> =
    LazyLock::new(|| Regex::new(r"^[^\n]{0,60}(?:이에요|예요|찾았어요|보여\s*드릴게요|준비했어요|띄웠어요)[.! ]*$").expect("고정 정규식"));

/// 답 하나에 딸린 것.
#[derive(Default)]
struct Shown {
    media: Vec<Value>,
    find: Option<Value>,
    say: Vec<String>,
    /// 인터넷에서 사진을 찾았는데 하나도 없었다
    none: bool,
}

/// 답(whole)에 적힌 대로 찾아 붙인다 → (보일 답, 답 자리에 딸릴 것). 적힌 것이 없으면 답 그대로. said 는 받은 말, choose 는 찾은 사진을 보고 고르는 것.
pub(super) fn dress(s: &Store, web: &Web, seen: &Seen, choose: Choose, said: &str, whole: &str, mut ans: String) -> (String, Map<String, Value>) {
    let (mut out, mut lost) = (Shown::default(), None);
    let (mut names, mut unsaid, mut most): (Vec<String>, _, usize) = (vec![], None, 1);
    let rich = rich::enrich(web, &ans, &|name, found| if found { seen.found(name) } else { seen.subject(s, said, name) }, choose);
    let carded = rich::names(&ans);
    // 사진을 보자는 말이었는데 카드에 붙일 것이 없었다
    if rich.as_ref().is_some_and(|r| r.media.is_empty()) && !carded.is_empty() && said.contains("사진") {
        ans.push_str("\n\n맞는 사진을 찾지 못해서 사진 없이 적었어요.");
    }
    for line in marks::shows(whole).into_iter().filter(|l| !NONE.is_match(l) && draw::read(l).is_none()) {
        if let Some(c) = WEB.captures(&line) {
            if carded.iter().any(|n| *n == c[1]) {
                continue; // 카드에 이미 나온 이름
            }
            most = c.get(2).and_then(|n| n.as_str().parse().ok()).unwrap_or(2).clamp(most, 4);
            match seen.subject(s, said, &c[1]) {
                Some(what) if names.contains(&what) => {}
                Some(what) => names.push(what),
                None => unsaid = unsaid.or(Some(format!("{} 사진", &c[1]))),
            }
        } else if let Some(c) = LOOK.captures(&line) {
            out.look(s, &c[1]);
        } else if let Some(name) = out.file(&line) {
            lost.get_or_insert(name);
        }
    }
    if !names.is_empty() {
        out.web(photos::gather(web, &names, most, choose));
    } else if let Some(name) = unsaid {
        out.look(s, &name);
    }
    // 적힌 자리에 없고 달리 보일 것도 없으면 그 이름으로 찾아본다
    if let Some(name) = lost.filter(|_| out.media.is_empty() && out.say.is_empty()) {
        out.look(s, &name);
    }
    let (ans, mut extra) = out.finish(ans);
    if let Some(got) = rich {
        let media = extra.entry("media").or_insert_with(|| json!([]));
        media.as_array_mut().into_iter().for_each(|m| m.extend(got.media.iter().cloned()));
        if got.media.is_empty() && media == &json!([]) {
            extra.shift_remove("media");
        }
        extra.insert("rich".into(), got.rich);
    }
    (ans, extra)
}

/// 답에 적힌 대로 찾는 데 시간이 걸리는 것이면 그동안 알릴 말(doing).
pub(super) fn seeks(whole: &str) -> Option<(&'static str, &'static str)> {
    let lines = marks::shows(whole);
    match () {
        _ if lines.iter().any(|l| WEB.is_match(l)) || !rich::names(whole).is_empty() => Some(("photo", "사진 찾는 중")),
        _ if lines.iter().any(|l| LOOK.is_match(l)) => Some(("find", "파일 찾는 중")),
        _ => None,
    }
}

/// 앞 답 아래에 plop 이 붙인 것. 답한 AI 는 `[보여주기]` 줄만 썼을 뿐 무엇이 보였는지 모른다.
pub(super) fn beneath(s: &Store, reply: i64) -> Option<String> {
    static LINK: LazyLock<Regex> = LazyLock::new(|| Regex::new(r"\(https?://[^)]*\)").expect("고정 정규식"));
    let row = s.one("SELECT text, extra FROM talk WHERE id=?", [reply])?;
    let extra = row.json("extra");
    let name = |m: &Value| {
        let name = [&m["caption"], &m["name"]].into_iter().map(st).find(|n| !n.is_empty()).unwrap_or("");
        if truthy(&m["about"]) {
            return format!("{name} (인터넷 사진, 실린 글의 제목은 {})", st(&m["about"]));
        }
        // 어디 두었냐고 묻거나 다른 일에 쓰라고 하기도 한다
        let drawn = truthy(&m["drawn"]).then_some(&m["url"]).and_then(|u| find::behind(st(u)));
        drawn.map_or(name.into(), |p| format!("{name} (plop 이 그린 그림, 파일은 {})", p.display()))
    };
    let names = extra["media"].as_array()?.iter().map(name).collect::<Vec<_>>().join(", ");
    let end = tail(&one_line(&LINK.replace_all(row.s("text"), "")), 240);
    Some(format!("[바로 앞 답 아래에 plop 이 붙인 것]\n- {names}\n- 화면에 보인 글의 끝: {end}\n\n"))
}

/// Mac 판은 그림의 자리만 적어 두고(extra.media_files) 볼 때마다 주소를 지었다. 옮겨 온 옛 대화의 그림도 보이게 지금의 꼴로 바꿔 적는다.
pub(super) fn carry_over(s: &Store) {
    for r in s.q("SELECT id, extra FROM talk WHERE extra LIKE '%\"media_files\"%'", []) {
        let (mut extra, mut media, mut urls) = (r.json("extra"), vec![], vec![]);
        for f in extra["media_files"].as_array().into_iter().flatten() {
            let made = files::find(st(&f["path"])).and_then(|p| item(&p, st(&f["caption"])));
            urls.push(made.as_ref().map_or(Value::Null, |m| m["url"].clone()));
            // 지도와 영상의 첫 장면은 카드 안에만 보인다
            let Some(mut m) = made.filter(|_| !["map", "video"].contains(&st(&f["in"]))) else { continue };
            for key in ["drawn", "in"] {
                if truthy(&f[key]) {
                    m[key] = f[key].clone(); // drawn: 이어 말하면 이 그림을 고친다
                }
            }
            media.push(m);
        }
        if let Some(m) = extra.as_object_mut().filter(|_| urls.iter().any(|u| !u.is_null())) {
            m.shift_remove("media_files");
            if !media.is_empty() {
                m.insert("media".into(), json!(media));
            }
            if let Some(rich) = m.get_mut("rich") {
                rich::carried(rich, &urls);
            }
            s.x("UPDATE talk SET extra=? WHERE id=?", (extra.to_string(), r.i("id")));
        }
    }
}

/// 파일 하나를 답 아래에 띄우는 꼴로. 보여 주면 안 되는 파일이면 None.
pub(super) fn item(path: &Path, caption: &str) -> Option<Value> {
    let f = find::one(path)?;
    // 글과 웹 문서는 눌러서 여는 파일로 놓는다
    let kind = Some(st(&f["kind"])).filter(|k| !["text", "html"].contains(k)).unwrap_or("file");
    let mut item = json!({"kind": kind, "url": f["url"], "name": f["name"]});
    let thumb = if kind == "file" { Value::Null } else { f["thumb"].clone() };
    for (key, v) in [("thumb", thumb), ("preview", f["preview"].clone()), ("play_url", f["play_url"].clone()), ("caption", json!(head(&one_line(caption), 60)))]
    {
        if truthy(&v) {
            item[key] = v;
        }
    }
    pics::measure(&mut item, path);
    Some(item)
}

impl Shown {
    /// "자리 | 설명" 한 줄을 붙인다. 그 자리에 없거나 보여 주면 안 되는 파일이면 그 이름을 준다.
    fn file(&mut self, line: &str) -> Option<String> {
        let (place, caption) = line.split_once('|').unwrap_or((line, ""));
        let place = files::unwrap(place);
        let Some(item) = files::find(&place).and_then(|p| item(&p, caption)) else {
            let name = place.rsplit(['/', '\\']).next().unwrap_or(&place);
            return Some(name.rsplit_once('.').map_or(name, |n| n.0).to_string());
        };
        if self.media.len() < MOST && !self.media.iter().any(|m| m["url"] == item["url"]) {
            self.media.push(item);
        }
        None
    }

    /// 인터넷에서 받아 온 사진.
    fn web(&mut self, got: photos::Found) {
        self.say.push(got.say);
        self.none = got.files.is_empty();
        for f in got.files {
            self.file(&format!("{} | {}", f.path.display(), f.caption));
            if let Some(m) = self.media.last_mut() {
                (m["name"], m["about"]) = (json!(f.name), json!(f.about)); // 받아 둔 파일의 이름은 뜻 없는 글자다
            }
        }
    }

    /// 말로 찾는다. 답 하나에 한 번만.
    fn look(&mut self, s: &Store, q: &str) {
        if self.find.is_some() {
            return;
        }
        let some = |v: &Value| v["items"].as_array().is_some_and(|a| !a.is_empty());
        let mut got = find::look(s, q, "", FOUND);
        if !some(&got) && got["where"] == "file" {
            got = Some(find::look(s, q, "plop", MOST)).filter(some).unwrap_or(got);
        }
        let got = Got::new(got);
        self.say.push(got.told());
        self.find = Some(got.card());
    }

    fn finish(self, ans: String) -> (String, Map<String, Value>) {
        // "찾아볼게요." 는 찾은 것이 곧바로 보이니 덜어 낸다. 사진이라고 말했는데 하나도 찾지 못했을 때도
        let idle = !self.say.is_empty() && marks::is_ack(&ans) || self.none && SHOWS.is_match(&ans);
        let ans = if idle { String::new() } else { ans };
        let mut lines: Vec<String> = std::iter::once(ans).chain(self.say).filter(|l| !l.is_empty()).collect();
        let mut extra = Map::new();
        if !self.media.is_empty() {
            if lines.is_empty() {
                lines.push(READY.into());
            }
            extra.insert("media".into(), json!(self.media));
        }
        if let Some(f) = self.find {
            extra.insert("find".into(), f);
        }
        (lines.join("\n\n"), extra)
    }
}

/// 찾은 것(threads::find::look)을 말과 화면의 칸으로.
struct Got {
    raw: Value,
    words: String,
    thing: &'static str,
    shown: usize,
    total: usize,
}

impl Got {
    fn new(raw: Value) -> Self {
        let words = raw["words"].as_array().into_iter().flatten().map(st).collect::<Vec<_>>().join(" ");
        let thing = if raw["where"] == "photo" { "사진" } else { "파일" };
        let (shown, total) = (raw["items"].as_array().map_or(0, Vec::len), int(&raw["total"]) as usize);
        Self { raw, words, thing, shown, total }
    }

    fn places(&self) -> Vec<&str> {
        self.raw["places"].as_array().into_iter().flatten().map(st).collect()
    }

    fn told(&self) -> String {
        let Got { raw, words, thing, shown, total } = self;
        if *shown == 0 {
            let what = if words.is_empty() { "최근 ".into() } else { format!("'{}'에 맞는 ", st(&raw["q"])) };
            let places = self.places().join(", ");
            let end = if jong(&places) { "이에요" } else { "예요" };
            return format!("{what}{thing}을 찾지 못했어요. 찾아본 곳은 {places}{end}.");
        }
        let more = total > shown;
        let first = match () {
            _ if raw["where"] == "plop" => format!("plop 이 한 일에서 {total}개 찾았어요."),
            _ if (words.is_empty() || truthy(&raw["days"])) && more => format!("최근 {thing}부터 보여 줄게요. {total}개 가운데 최근 {shown}개예요."),
            _ if words.is_empty() || truthy(&raw["days"]) => format!("최근 {thing}부터 보여 줄게요. {shown}개예요."),
            _ if raw["loose"] == true => format!("'{words}'에 꼭 맞는 이름은 없어서 비슷한 것 {total}개를 찾았어요."),
            _ if more => format!("{total}개 찾았어요. 최근 {shown}개부터 보여 줄게요."),
            _ => format!("{total}개 찾았어요."),
        };
        let rows = raw["items"].as_array().into_iter().flatten().map(|i| {
            let parts = [st(&i["name"]), st(&i["title"]), st(&i["where"]), st(&i["day"]), &head(st(&i["summary"]), 80)];
            format!("- {}", parts.into_iter().filter(|p| !p.is_empty()).collect::<Vec<_>>().join(" · "))
        });
        std::iter::once(first).chain(rows).collect::<Vec<_>>().join("\n")
    }

    /// 눌러서 좁히거나 넓히는 단추.
    fn chips(&self) -> Vec<Value> {
        let Got { raw, words, thing, shown, total } = self;
        let chip = |label: &str, send: String, mode: Option<&str>| {
            let mut c = json!({"label": label, "send": send});
            if let Some(m) = mode {
                c["mode"] = json!(m);
            }
            c
        };
        let (photo, q) = (raw["where"] == "photo", st(&raw["q"]));
        let mut out = vec![];
        if *shown == 0 && !words.is_empty() {
            out.push(chip("인터넷에서 찾기", format!("{q} 인터넷에서 검색해 줘"), Some("ask")));
            if photo {
                let send = format!("{} 에 있는 사진들을 직접 열어 보고 '{q}'에 맞는 것을 찾아서 어디 있는지 알려 줘", pc!("PC"));
                out.push(chip("사진을 열어 보며 찾기", send, Some("task")));
            }
        } else if raw["where"] != "plop" && *shown > 0 && (words.is_empty() || total > shown) {
            let base = if words.is_empty() { String::new() } else { format!("{words} ") };
            if photo && raw["kind"] != "shot" {
                out.push(chip("스크린샷만", format!("{base}스크린샷 찾아줘"), None));
            }
            if !truthy(&raw["when"]) {
                out.push(chip("오늘 것만", format!("오늘 {base}{thing} 찾아줘"), None));
                out.push(chip("이번 주", format!("이번 주 {base}{thing} 찾아줘"), None));
            }
            if self.places().len() > 1 {
                out.push(chip("다운로드에서", format!("다운로드 폴더에서 {base}{thing} 찾아줘"), None));
            }
        }
        out
    }

    fn card(&self) -> Value {
        let mut card = json!({"where": self.raw["where"], "q": self.raw["q"], "total": self.total, "items": self.raw["items"], "places": self.places()});
        let chips = self.chips();
        if !chips.is_empty() {
            card["chips"] = json!(chips);
        }
        card
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::reading::photos::Group;
    use crate::reading::site::{answer, page, png, Site};

    /// 후보를 모두 맞다고 하는 눈.
    fn all(groups: &[Group]) -> Option<Vec<Vec<usize>>> {
        Some(groups.iter().map(|g| (0..g.rows.len().min(g.most)).collect()).collect())
    }

    #[test]
    fn a_picture_from_the_web_is_shown_with_where_it_is_from() {
        let room = crate::result::files::tests::room();
        let s = &room.app().store;
        let site = Site::new(|host, _| match host {
            "search.daum.net" => {
                page(r#"{ndid64:"1",url:"https://search1.daumcdn.net/argon/a/b",docurl:"https://zoo.example/1",org_title:"판다 보러 가기",thumbnail:"x"}"#)
            }
            "search1.daumcdn.net" => answer("200 OK", "Content-Type: image/png", &png(260)),
            _ => answer("404 Not Found", "", b""),
        });
        let seen = Seen::default();
        let dress = |whole: &str, ans: &str| dress(s, &site.web(), &seen, &all, "판다 사진 보여 줘", whole, ans.into());
        assert_eq!(dress("네.", "네."), ("네.".into(), Map::new()));
        assert_eq!(dress("네.\n[보여주기] 없음", "네.").0, "네.");
        let (said, extra) = dress("찾아볼게요.\n[보여주기] 웹 사진: 판다 | 2", "찾아볼게요.");
        assert_eq!(said, "판다 사진 1장이에요. [출처 1](https://zoo.example/1)");
        assert_eq!((&extra["media"][0]["kind"], &extra["media"][0]["caption"]), (&json!("image"), &json!("판다")));
        let told = beneath(s, s.add_talk("hub", &said, true, Value::Object(extra))).unwrap();
        assert!(told.contains("- 판다 (인터넷 사진, 실린 글의 제목은 판다 보러 가기)\n"), "{told}");
        // 사람이 말하지 않은 이름은 인터넷에 보내지 않고 이 컴퓨터에서 찾는다
        let (said, extra) = dress("[보여주기] 웹 사진: 김민수", "");
        assert!(said.contains("찾지 못했어요") && extra["find"]["where"] == "photo", "{said}");
    }

    #[test]
    fn each_of_several_things_gets_its_own_picture() {
        let room = crate::result::files::tests::room();
        let s = &room.app().store;
        let site = Site::new(|host, path| match host {
            "search.daum.net" if path.contains(&url_part("없는집")) => page(""),
            "search.daum.net" => {
                let n = path.len();
                page(&format!(r#"{{ndid64:"1",url:"https://search1.daumcdn.net/argon/a/{n}",docurl:"https://food.example/{n}",thumbnail:"x"}}"#))
            }
            "search1.daumcdn.net" => answer("200 OK", "Content-Type: image/png", &png(260 + path.rsplit('/').next().unwrap().parse::<u32>().unwrap())),
            _ => answer("404 Not Found", "", b""),
        });
        let seen = Seen::default();
        seen.add("소금집 밀가루집 없는집");
        let dress = |whole: &str, ans: &str| dress(s, &site.web(), &seen, &all, "전부 사진 보여 줘", whole, ans.into());
        let four = ["소금집", "밀가루집", "없는집", "소금집"].map(|n| format!("\n[보여주기] 웹 사진: {n} | 2")).concat();
        let (said, extra) = dress(&four, "세 곳의 사진이에요.");
        let captions: Vec<&str> = extra["media"].as_array().unwrap().iter().map(|m| st(&m["caption"])).collect();
        assert_eq!(captions, ["소금집", "밀가루집"]);
        assert!(
            said.starts_with("세 곳의 사진이에요.\n\n사진 출처: [소금집](https://food.example/") && said.contains("찾지 못해서") && said.contains("[없는집]")
        );
        let reply = s.add_talk("hub", &said, true, Value::Object(extra));
        let told = beneath(s, reply).unwrap();
        assert!(told.contains("- 소금집, 밀가루집\n") && told.contains("[없는집]") && !told.contains("http"), "{told}");
        let (said, extra) = dress("[보여주기] 웹 사진: 없는집 | 2", "없는집 사진이에요.");
        assert!(said.starts_with("맞는 사진을 찾지 못해서") && extra.is_empty(), "{said}");
    }

    #[test]
    fn cards_without_a_right_picture_say_so_only_when_pictures_were_asked_for() {
        let room = crate::result::files::tests::room();
        let site = Site::new(|_, _| page(""));
        let answer = "두 새예요.\n\n```카드\n달새 | 노란 부리 | 달새\n```";
        let dress = |said: &str| dress(&room.app().store, &site.web(), &Seen::default(), &all, said, answer, answer.into()).0;
        assert!(dress("달새 사진 보여 줘").ends_with("\n\n맞는 사진을 찾지 못해서 사진 없이 적었어요."));
        assert_eq!(dress("달새 알려 줘"), answer);
    }

    #[test]
    fn pictures_of_an_older_plop_are_still_there() {
        let room = crate::result::files::tests::room();
        std::fs::write(room.join("표.png"), b"png").unwrap();
        let s = &room.app().store;
        let old = |path: String| {
            s.add_talk("hub", "그렸어요.", true, json!({"job": 3, "media_files": [{"path": path, "kind": "image", "name": "표.png", "caption": "이번 달"}]}))
        };
        let (kept, gone) = (old(room.join("표.png").to_string_lossy().into_owned()), old("/없는/그림.png".into()));
        carry_over(s);
        let extra = s.talk_extra(kept);
        assert_eq!((&extra["media"][0]["kind"], &extra["media"][0]["caption"], &extra["job"]), (&json!("image"), &json!("이번 달"), &json!(3)));
        assert!(st(&extra["media"][0]["url"]).starts_with('/') && extra["media_files"].is_null());
        assert!(s.talk_extra(gone)["media_files"].is_array(), "지금 안 보이는 것은 다음에 켤 때 다시 찾는다");
    }

    #[test]
    fn cards_and_the_map_of_an_older_plop_keep_their_pictures() {
        let room = crate::result::files::tests::room();
        let s = &room.app().store;
        let files: Vec<Value> = [("온실.png", "cards"), ("낮.png", "map"), ("밤.png", "map"), ("없는.png", "cards")]
            .map(|(name, place)| {
                if name != "없는.png" {
                    std::fs::write(room.join(name), name).unwrap();
                }
                json!({"path": room.join(name), "kind": "image", "name": name, "caption": name, "in": place})
            })
            .to_vec();
        let rich = json!({"items": [{"photo": 0, "addr": "달빛시 1"}, {"photo": 3}], "map": {"light": 1, "dark": 2, "pins": [{"card": 0, "x": 0.5, "y": 0.5}]}, "at": 0});
        let id = s.add_talk("hub", "두 곳이에요.", true, json!({"media_files": files, "rich": rich}));
        carry_over(s);
        let extra = s.talk_extra(id);
        let (media, rich) = (extra["media"].as_array().unwrap(), &extra["rich"]);
        assert_eq!((media.len(), &media[0]["in"], &rich["items"][0]["photo"]), (1, &json!("cards"), &media[0]["url"]), "지도는 답 아래에 되풀이하지 않는다");
        assert!(
            st(&rich["map"]["light"]).starts_with('/')
                && st(&rich["map"]["dark"]).starts_with('/')
                && rich["items"][1]["photo"].is_null()
                && rich["at"].is_null()
        );
    }

    #[test]
    fn found_files_are_told_with_ways_to_narrow() {
        let item = json!({"name": "제주.jpg", "where": "다운로드", "day": "어제 10:00"});
        let raw = |items: Value, total: i64| json!({"where": "photo", "q": "제주 사진", "words": ["제주"], "items": items, "total": total, "places": ["다운로드", "바탕 화면"]});
        let got = Got::new(raw(json!([item]), 3));
        assert_eq!(got.told(), "3개 찾았어요. 최근 1개부터 보여 줄게요.\n- 제주.jpg · 다운로드 · 어제 10:00");
        assert_eq!(got.chips().len(), 4);
        let none = Got::new(raw(json!([]), 0));
        assert_eq!(none.told(), "'제주 사진'에 맞는 사진을 찾지 못했어요. 찾아본 곳은 다운로드, 바탕 화면이에요.");
        assert_eq!(none.card()["chips"][0]["mode"], "ask");
    }
}
