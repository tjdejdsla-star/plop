//! 대화 말풍선(talk 표).
use super::*;
use crate::result::{dress::dress, passed};
use crate::rich;
use crate::threads::handed;
use regex::Regex;
use std::sync::LazyLock;

static ATT: LazyLock<Regex> = LazyLock::new(|| Regex::new(r"(?s)(?:^|\r?\n\r?\n?)\[첨부\]\r?\n(- (?:표시 |사진: |음성: |문서: |영상[: ]).*)$").unwrap());
static PIC: LazyLock<Regex> =
    LazyLock::new(|| Regex::new(r"(?m)^- 사진: .*?[/\\]첨부[/\\](\d{4}-\d{2}-\d{2})[/\\](\d{6}-\d+(?:-\d+)?\.(?:jpg|png|webp|gif))\s*$").unwrap());
static PIC_NAME: LazyLock<Regex> = LazyLock::new(|| Regex::new(r"^\d{4}-\d{2}-\d{2}/\d{6}-\d+(?:-\d+)?\.(?:jpg|png|webp|gif)$").unwrap());
static VIDEO: LazyLock<Regex> = LazyLock::new(|| {
    Regex::new(r"(?m)^- 영상[^\r\n]*?[/\\]첨부[/\\](\d{4}-\d{2}-\d{2})[/\\](\d{6}-\d+(?:-\d+)?)(?:-영상기록\.md|\.(mp4|mov|m4v))\s*$").unwrap()
});

/// 글 끝에 붙은 [첨부] 덩어리(머리 줄 빼고).
pub fn att_block(text: &str) -> Option<&str> {
    ATT.captures(text).and_then(|c| c.get(1)).map(|m| m.as_str())
}

/// [첨부] 덩어리에서 저장해 둔 사진만 골라 "날짜/파일이름" 으로.
pub fn talk_pics(text: &str) -> Vec<String> {
    att_block(text).map(|b| PIC.captures_iter(b).map(|c| format!("{}/{}", &c[1], &c[2])).collect()).unwrap_or_default()
}

/// 대화 글에서 안쪽 [첨부] 지시를 떼고 (사람에게 보일 글, 짧은 첨부 표시)를 준다.
pub fn split_talk_att(text: &str) -> (String, String) {
    let Some(m) = ATT.captures(text) else { return (text.to_string(), String::new()) };
    let body = text[..m.get(0).unwrap().start()].trim_end().to_string();
    let (mut pic, mut vid, mut snd, mut doc, mut etc) = (0, 0, 0, 0, 0);
    let spots = m[1].lines().filter(|l| l.starts_with("- 표시 ")).count();
    for line in m[1].lines().filter(|_| spots == 0) {
        match () {
            _ if line.starts_with("- 사진:") => pic += 1,
            _ if line.starts_with("- 영상") => vid += 1,
            _ if line.starts_with("- 음성:") => snd += 1,
            _ if line.starts_with("- 문서:") => doc += 1,
            _ if line.starts_with("- ") => etc += 1,
            _ => {}
        }
    }
    let mut parts = if spots > 0 { vec![format!("{spots}곳 표시")] } else { vec![] };
    for (n, one, many) in [(pic, "사진", "장"), (vid, "영상", "개"), (snd, "음성", "개"), (doc, "파일", "개")] {
        match n {
            0 => {}
            1 => parts.push(format!("{one} 첨부")),
            n => parts.push(format!("{one} {n}{many} 첨부")),
        }
    }
    if etc > 0 && parts.is_empty() {
        parts.push(format!("첨부 {etc}개"));
    }
    let att = if parts.is_empty() { "첨부 파일".to_string() } else { parts.join(" · ") };
    if body.is_empty() {
        (att, String::new())
    } else {
        (body, att)
    }
}

/// 답 아래에 띄울 파일(talk/shown.rs)은 화면이 extra 밖의 media 에서 읽는다. 카드에 끼울 것(rich)은 result::dress 가 덩이에 끼우고 뗀다.
fn lift_media(extra: &mut Map<String, Value>, row: &mut Value) {
    if let Some(v) = extra.shift_remove("media") {
        row["media"] = v;
    }
    if let Some(v) = extra.shift_remove("rich") {
        row[rich::FOUND] = v;
    }
}

impl Store {
    /// 말풍선 하나. role 은 "me"(사용자)나 "hub"(plop).
    pub fn add_talk(&self, role: &str, text: &str, done: bool, extra: Value) -> i64 {
        let mut extra = extra.as_object().cloned().unwrap_or_default();
        let (mut body, mut att, mut pics) = (text.to_string(), None, None);
        if role == "me" {
            let found = talk_pics(text);
            pics = (!found.is_empty()).then(|| json!(found).to_string());
            if let Some(raw) = att_block(text) {
                extra.entry("_att_raw").or_insert_with(|| json!(raw));
            }
            let (b, a) = split_talk_att(text);
            body = b;
            att = (!a.is_empty()).then_some(a);
        } else {
            body = crate::voice::polish(&body, true);
        }
        let extra = (!extra.is_empty()).then(|| Value::Object(extra).to_string());
        self.ins("INSERT INTO talk(role,text,at,done,att,pics,extra) VALUES(?,?,?,?,?,?,?)", (role, body, now(), done as i64, att, pics, extra))
    }

    /// 답을 늘려 쓰거나 끝낸다. extra 가 None 이면 딸린 것은 그대로 둔다.
    pub fn set_talk(&self, tid: i64, text: &str, done: bool, failed: bool, extra: Option<Value>) {
        self.set_talk_quiet(tid, text, done, failed, extra);
        if done {
            self.changed();
        }
    }

    pub fn set_talk_quiet(&self, tid: i64, text: &str, done: bool, failed: bool, extra: Option<Value>) {
        let text = crate::voice::polish(text, done); // 말끝은 다 쓴 뒤에만 고친다
        let mut ev = json!({"id": tid, "text": text, "done": done, "failed": failed});
        let asked = self.one("SELECT text FROM talk WHERE id<? AND role='me' ORDER BY id DESC LIMIT 1", [tid]);
        dress(self, &mut ev, asked.as_ref().map_or("", |r| r.s("text")));
        match &extra {
            None => {
                self.x("UPDATE talk SET text=?, done=?, failed=? WHERE id=?", (&text, done as i64, failed as i64, tid));
            }
            Some(new) => {
                let mut new = new.as_object().cloned().unwrap_or_default();
                // 어느 말의 답인지는 딸린 것을 바꿔도 남긴다(대화방이 답을 찾는 끈)
                let keep = self.talk_extra(tid)["reply_to"].clone();
                if !keep.is_null() && !new.contains_key("reply_to") {
                    new.insert("reply_to".into(), keep);
                }
                let saved = (!new.is_empty()).then(|| Value::Object(new.clone()).to_string());
                self.x("UPDATE talk SET text=?, done=?, failed=?, extra=? WHERE id=?", (&text, done as i64, failed as i64, saved, tid));
                lift_media(&mut new, &mut ev);
                if !new.is_empty() {
                    ev["extra"] = Value::Object(new);
                }
            }
        }
        if let Some(th) = self.talk_thread(tid, extra.as_ref()) {
            ev["thread"] = th;
        }
        passed::live(self, tid, &mut ev);
        self.emit("talk", ev);
    }

    pub fn talk_extra(&self, tid: i64) -> Value {
        self.one("SELECT extra FROM talk WHERE id=?", [tid]).map(|r| r.json("extra")).unwrap_or(Value::Null)
    }

    pub fn set_talk_engine(&self, tid: i64, engine: &str, why: Option<&str>) {
        self.x("UPDATE talk SET engine=?, why=? WHERE id=?", (engine, why, tid));
    }

    /// 이 말풍선이 이어진 스레드 {id, title, project} 또는 None.
    pub fn talk_thread(&self, tid: i64, extra: Option<&Value>) -> Option<Value> {
        let of = |kind: &str, id: i64| {
            self.one("SELECT t.id, t.title, t.project FROM thread_items i JOIN threads t ON t.id=i.thread WHERE i.kind=? AND i.ref=?", (kind, id))
        };
        let row = of("talk", tid).or_else(|| {
            let e = extra?;
            let moved = int(&e["relocated"]["thread"]);
            if moved > 0 {
                return self.one("SELECT id, title, project FROM threads WHERE id=?", [moved]);
            }
            let job = if truthy(&e["job"]) { int(&e["job"]) } else { int(&e["trace"]["jobs"][0]["id"]) };
            (job > 0).then(|| of("job", job)).flatten()
        })?;
        Some(json!({"id": row.i("id"), "title": row.s("title"), "project": row.os("project")}))
    }

    /// 화면에 보일 최근 말풍선들(오래된 것부터).
    pub fn talk_list(&self, n: i64) -> Vec<Value> {
        let mut rows = self.q("SELECT * FROM talk ORDER BY id DESC LIMIT ?", [n]);
        rows.reverse();
        self.talk_shown(&rows)
    }

    /// 이어진 말풍선들을 화면에 그릴 글로. plop 의 말은 바로 앞의 내 말에 맞춰 다듬는다.
    fn talk_shown(&self, rows: &[Row]) -> Vec<Value> {
        let mut asked = "";
        let mut out = vec![];
        for r in rows {
            let mut d = self.talk_public(r);
            if r.s("role") == "me" {
                asked = r.s("text");
            } else {
                dress(self, &mut d, asked);
            }
            out.push(d);
        }
        passed::conversation(self, &mut out);
        out
    }

    /// 이 말보다 앞의 말 n 개와, 그 앞에 더 있나. 오래된 것부터 온다.
    pub fn talk_before(&self, id: i64, n: i64) -> (Vec<Value>, bool) {
        let mut rows = self.q("SELECT * FROM talk WHERE id<? ORDER BY id DESC LIMIT ?", [id, n + 1]);
        let more = rows.len() as i64 > n;
        rows.truncate(n as usize);
        rows.reverse();
        (self.talk_shown(&rows), more)
    }

    pub fn talk_public(&self, r: &Row) -> Value {
        let mut text = r.s("text").to_string();
        let mut att = r.os("att").map(String::from);
        let mut raw = String::new();
        let mine = r.s("role") == "me";
        let mut parts = vec![];
        if mine {
            if let Some(b) = att_block(&text) {
                raw = b.to_string();
            }
            let (t, a) = split_talk_att(&text);
            let word = handed::shown(self, &t, st(&r.json("extra")["handed"]["why"]), crate::threads::of(self, "talk", r.i("id")));
            handed::Said { text, parts } = word.unwrap_or(handed::Said::own(t));
            att = att.or((!a.is_empty()).then_some(a));
        }
        let mut d = json!({"id": r.i("id"), "role": r.s("role"), "text": text, "at": hm(r.f("at")), "day": day(r.f("at")), "done": r.b("done")});
        if !parts.is_empty() {
            d["parts"] = json!(parts);
        }
        if let Some(a) = att {
            d["att"] = json!(a);
        }
        if r.b("failed") {
            d["failed"] = json!(true);
        }
        for k in ["engine", "why"] {
            if let Some(v) = r.os(k) {
                d[k] = json!(v);
            }
        }
        if r.json("many").is_object() {
            d["many"] = r.json("many"); // 여러 AI 에게 같이 물은 답: 같은 id 끼리 나란히 놓는다
        }
        let mut extra = r.json("extra");
        if let Some(m) = extra.as_object_mut() {
            if let Some(v) = m.shift_remove("_att_raw") {
                raw = st(&v).to_string();
            }
            lift_media(m, &mut d);
            if !m.is_empty() {
                d["extra"] = extra.clone();
            }
        }
        if mine {
            let kept = r.json("pics").as_array().map(|a| a.iter().map(|v| st(v).to_string()).collect()).unwrap_or_default();
            self.attached(&mut d, kept, &raw);
        }
        if let Some(th) = self.talk_thread(r.i("id"), Some(&extra)) {
            d["thread"] = th;
        }
        d
    }

    /// 말에 붙여 보낸 사진과 영상. raw 는 [첨부] 덩어리, kept 는 따로 적어 둔 사진 이름.
    fn attached(&self, d: &mut Value, mut pics: Vec<String>, raw: &str) {
        if !raw.is_empty() {
            pics.extend(talk_pics(&format!("[첨부]\n{raw}")));
            let videos = self.talk_videos(raw);
            if !videos.is_empty() {
                d["videos"] = json!(videos);
            }
        }
        let mut seen = std::collections::HashSet::new();
        pics.retain(|p| PIC_NAME.is_match(p) && seen.insert(p.clone()));
        if !pics.is_empty() {
            d["pics"] = json!(pics.iter().map(|p| format!("/att/{p}")).collect::<Vec<_>>());
        }
    }

    /// 내 말풍선에 놓을 것(att, pics, videos)을 it 에 옮긴다. 프로젝트 대화와 스레드가 첫 화면의 대화와 같은 것을 보인다.
    pub fn put_attached(&self, it: &mut Value, r: &Row) {
        let mut d = self.talk_public(r);
        for k in ["att", "pics", "videos"] {
            if !d[k].is_null() {
                it[k] = d[k].take();
            }
        }
    }

    /// 대화를 거치지 않은 말(entries)의 글에서.
    pub fn put_attached_text(&self, it: &mut Value, text: &str) {
        if let Some(raw) = att_block(text) {
            it["att"] = json!(split_talk_att(text).1);
            self.attached(it, vec![], raw);
        }
    }

    /// 같은 말의 기록 번호로만 잇는다. 예전 장면을 틀 수 있는 영상으로 보이지 않는다.
    fn talk_videos(&self, raw: &str) -> Vec<Value> {
        let mut out = vec![];
        for c in VIDEO.captures_iter(raw).take(10) {
            let (day, stem) = (&c[1], &c[2]);
            let dir = crate::conf::attach_dir().join(day);
            let url = format!("/att/{day}/{stem}");
            let frames: Vec<String> = (1..5).filter(|i| dir.join(format!("{stem}-장면-{i}.jpg")).is_file()).map(|i| format!("{url}-frame-{i}.jpg")).collect();
            let kinds: Vec<&str> = c.get(3).map(|m| vec![m.as_str()]).unwrap_or(vec!["mp4", "mov", "m4v"]);
            let play: Vec<String> = kinds.iter().filter(|e| dir.join(format!("{stem}.{e}")).is_file()).map(|e| format!("{url}.{e}")).collect();
            if !frames.is_empty() || play.len() == 1 {
                out.push(json!({"frames": frames, "url": if play.len() == 1 { Some(&play[0]) } else { None }}));
            }
        }
        out
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn attachments_leave_the_words() {
        let t = "이거 봐 줘\n\n[첨부]\n- 사진: C:\\Users\\a\\plop\\작업실\\첨부\\2026-12-23\\161500-1.jpg\n- 사진: C:\\x\\첨부\\2026-12-23\\161500-2.png";
        assert_eq!(split_talk_att(t), ("이거 봐 줘".into(), "사진 2장 첨부".into()));
        assert_eq!(talk_pics(t), vec!["2026-12-23/161500-1.jpg", "2026-12-23/161500-2.png"]);
        assert_eq!(split_talk_att("그냥 말"), ("그냥 말".into(), String::new()));
    }

    #[test]
    fn talk_can_be_turned_back_to_the_first_line() {
        let s = crate::store::tools::memory_store();
        let ids: Vec<i64> = (0..130).map(|n| s.add_talk("me", &format!("말 {n}"), true, Value::Null)).collect();
        let seen = |l: &[Value]| l.iter().map(|t| int(&t["id"])).collect::<Vec<_>>();
        assert_eq!(seen(&s.talk_list(60)), ids[70..]);
        let (page, more) = s.talk_before(ids[70], 60);
        assert_eq!((seen(&page), more), (ids[10..70].to_vec(), true));
        let (page, more) = s.talk_before(ids[10], 60);
        assert_eq!((seen(&page), more), (ids[..10].to_vec(), false));
        assert_eq!(s.talk_before(0, 60), (vec![], false));
    }

    #[test]
    fn a_reply_grows_and_ends() {
        let s = crate::store::tools::memory_store();
        let me = s.add_talk("me", "안녕", true, Value::Null);
        let it = s.add_talk("hub", "", false, json!({"reply_to": me}));
        s.set_talk(it, "반가", false, false, None);
        s.set_talk(it, "반가워요.", true, false, Some(json!({"find": 1})));
        let l = s.talk_list(30);
        assert_eq!(l.len(), 2);
        assert_eq!(l[1]["text"], "반가워요.");
        assert_eq!(l[1]["extra"], json!({"find": 1, "reply_to": me}));
        assert_eq!(l[1]["done"], true);
    }
}
