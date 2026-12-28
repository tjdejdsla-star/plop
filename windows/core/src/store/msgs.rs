//! 메신저(msgs 표): 에이전트가 보내고 사용자가 답한다. 오늘 자료(today)도 여기.
use super::*;

/// 소식 등급. 번호는 순서가 아니라 이름이다(5 조용한 보고보다 덜 중요하다는 뜻이 아님).
pub const NEWS: i64 = 6;

/// 에이전트가 보내는 말.
#[derive(Clone, Debug, Default)]
pub struct NewMsg {
    pub agent: String,
    pub text: String,
    /// info · report · alert · ask
    pub kind: String,
    pub options: Value,
    /// 답을 기다리는가
    pub wait: bool,
    /// 몇 초 뒤에 끝나는가
    pub ttl: Option<f64>,
    pub label: Option<String>,
    pub reply_to: Option<i64>,
    pub card: Value,
    /// 정해진 보고: 소리·바깥 알림 없이 모은다
    pub quiet: bool,
    pub level: Option<i64>,
    /// 같은 알림을 바꿔 쓸 이름
    pub nid: Option<String>,
    /// 알림을 누르면 갈 자리. 없으면 이 글 한 장이 열린다.
    /// `thread:3`, `job:7`, `memo`(찾아온 것), `memo:m5`(그 메모), `set:mac`(설정의 그 장) 처럼 적고,
    /// `/` 로 시작하면 글 한 장에서 더 볼 수 있는 plop 의 화면이다.
    pub open: Option<String>,
}

/// 알림 등급: 1 답 기다림 · 2 때 됨 · 3 문제 · 4 끝남 · 5 조용한 보고 · 6 소식
pub fn msg_level(kind: &str, waiting: bool, quiet: bool, level: Option<i64>) -> i64 {
    match () {
        _ if waiting => 1,
        _ if level.is_some_and(|l| (1..=NEWS).contains(&l)) => level.unwrap(),
        _ if quiet => 5,
        _ if kind == "alert" => 3,
        _ if kind == "report" => 4,
        _ => NEWS,
    }
}

impl Store {
    pub fn agent_touch(&self, agent: &str, label: Option<&str>) {
        let at = now();
        let label = label.map(|l| crate::voice::polish(l, false));
        self.x("INSERT OR IGNORE INTO agents(id,label,seen,created) VALUES(?,?,?,?)", (agent, label.as_deref().unwrap_or(agent), at, at));
        self.x("UPDATE agents SET seen=?, label=COALESCE(?,label) WHERE id=?", (at, label, agent));
    }

    pub fn agent_label(&self, agent: &str) -> String {
        self.one("SELECT label FROM agents WHERE id=?", [agent]).and_then(|r| r.os("label").map(String::from)).unwrap_or_else(|| agent.to_string())
    }

    pub fn msg_send(&self, m: NewMsg) -> i64 {
        let kind = if m.kind.is_empty() { "info" } else { &m.kind };
        let text = crate::voice::polish(&m.text, false);
        self.agent_touch(&m.agent, m.label.as_deref());
        let at = now();
        let waiting = m.wait || kind == "ask";
        let quiet = m.quiet && !waiting;
        let json_or_null = |v: &Value| truthy(v).then(|| v.to_string());
        let id = self.ins(
            "INSERT INTO msgs(agent,dir,kind,text,options,reply_to,status,at,expires,card,quiet,level,nid,open) VALUES(?,'in',?,?,?,?,?,?,?,?,?,?,?,?)",
            (
                &m.agent,
                kind,
                &text,
                json_or_null(&m.options),
                m.reply_to,
                if waiting { "waiting" } else { "" },
                at,
                m.ttl.map(|t| at + t),
                json_or_null(&m.card),
                quiet as i64,
                m.level,
                &m.nid,
                &m.open,
            ),
        );
        if let (Some(nid), Some(_), "alert") = (&m.nid, m.ttl, kind) {
            self.settle("agent=? AND nid=? AND id<?", (&m.agent, nid, id), false);
            // 같은 이름의 새 기다림 알림이 오면 앞의 것은 거둔다
        }
        self.x("UPDATE agents SET typing=0 WHERE id=?", [&m.agent]);
        let Some(row) = self.one("SELECT * FROM msgs WHERE id=?", [id]) else { return 0 };
        let public = self.msg_public(&row);
        self.emit("msg", public.clone());
        self.changed();
        if !quiet {
            let extra = json!({"id": id, "agent": m.agent, "kind": kind, "waiting": waiting, "level": public["level"], "nid": public["nid"], "rewrite": m.nid.is_some(), "open": public["to"]});
            self.notify("msg", &self.agent_label(&m.agent), &text, extra);
        }
        id
    }

    /// 사용자가 에이전트에게. reply_to 가 기다리던 물음이면 답한 것으로 표시한다. 없는 에이전트이거나 이미 답한 물음이면 None.
    pub fn msg_reply(&self, agent: &str, text: &str, reply_to: Option<i64>, option: Value) -> Option<i64> {
        let id = {
            let _g = self.lock();
            self.one("SELECT id FROM agents WHERE id=?", [agent])?;
            if let Some(to) = reply_to {
                let r = self.one("SELECT * FROM msgs WHERE id=? AND agent=? AND dir='in'", (to, agent))?;
                match r.s("status") {
                    "answered" | "expired" => return None,
                    "waiting" => {
                        let late = r.of("expires").is_some_and(|e| now() >= e);
                        self.x("UPDATE msgs SET status=? WHERE id=?", (if late { "expired" } else { "answered" }, to));
                        self.notify("clear", "", "", json!({"nids": [format!("msg-{to}")]}));
                        if late {
                            self.changed();
                            return None;
                        }
                    }
                    _ => {}
                }
            }
            let id = self.ins(
                "INSERT INTO msgs(agent,dir,kind,text,options,reply_to,status,at,read) VALUES(?,'out',?,?,?,?,'',?,1)",
                (agent, if reply_to.is_some() { "reply" } else { "say" }, text, (!option.is_null()).then(|| option.to_string()), reply_to, now()),
            );
            match reply_to {
                Some(to) => self.x("UPDATE msgs SET read=1 WHERE id=?", [to]),
                None => self.x("UPDATE msgs SET read=1 WHERE agent=? AND dir='in'", [agent]),
            };
            id
        };
        if let Some(r) = self.one("SELECT * FROM msgs WHERE id=?", [id]) {
            self.emit("msg", self.msg_public(&r));
        }
        self.changed();
        Some(id)
    }

    /// 물음의 답 {status: pending|answered|expired|none, text, option, id}. seconds 동안 기다릴 수 있다.
    pub fn msg_answer(&self, mid: i64, seconds: f64) -> Value {
        self.wait_for(seconds, || {
            let Some(m) = self.one("SELECT * FROM msgs WHERE id=? AND dir='in'", [mid]) else { return Some(json!({"status": "none"})) };
            if let Some(a) = self.one("SELECT * FROM msgs WHERE reply_to=? AND dir='out' ORDER BY id LIMIT 1", [mid]) {
                return Some(json!({"status": "answered", "id": a.i("id"), "text": a.s("text"), "option": a.json("options")}));
            }
            if m.s("status") == "closed" {
                return Some(json!({"status": "expired"})); // 답하지 않고 내 차례에서 뺐다
            }
            if m.s("status") == "expired" || m.of("expires").is_some_and(|e| now() >= e) {
                if self.x("UPDATE msgs SET status='expired' WHERE id=? AND status!='expired'", [mid]) > 0 {
                    self.changed();
                }
                return Some(json!({"status": "expired"}));
            }
            None
        })
        .unwrap_or_else(|| json!({"status": "pending"}))
    }

    /// 사용자가 이 에이전트에게 쓴 말들(번호 > after). 없으면 seconds 동안 기다린다.
    pub fn msg_inbox(&self, agent: &str, after: i64, seconds: f64) -> Vec<Value> {
        self.agent_touch(agent, None);
        let after = after.min(self.n("SELECT COALESCE(MAX(id),0) m FROM msgs", []));
        self.wait_for(seconds, || {
            let rows = self.q("SELECT * FROM msgs WHERE agent=? AND dir='out' AND id>? ORDER BY id LIMIT 50", (agent, after));
            (!rows.is_empty()).then(|| {
                rows.iter()
                    .map(|r| json!({"id": r.i("id"), "text": r.s("text"), "reply_to": r.oi("reply_to"), "at": r.f("at"), "option": r.json("options")}))
                    .collect()
            })
        })
        .unwrap_or_default()
    }

    /// 읽음으로. 번호, 에이전트, 모두 가운데 하나.
    pub fn msg_read(&self, agent: Option<&str>, mid: Option<i64>) {
        match (mid, agent) {
            (Some(id), _) => {
                self.x("UPDATE msgs SET read=1 WHERE id=? AND dir='in' AND read=0", [id]);
                for id in crate::pieces::same_notice(self, id) {
                    self.x("UPDATE msgs SET read=1 WHERE id=?", [id]);
                }
            }
            (None, Some(a)) => {
                self.x("UPDATE msgs SET read=1 WHERE agent=? AND dir='in' AND read=0", [a]);
            }
            _ => {
                self.x("UPDATE msgs SET read=1 WHERE dir='in' AND read=0", []);
            }
        }
        self.changed();
    }

    /// 끝 시각이 있는 기다림 알림을 읽음 + settled 로 거둔다(지우지 않음). 거둔 수.
    fn settle<P: Params + Clone>(&self, wher: &str, args: P, clear: bool) -> usize {
        let cond = format!("dir='in' AND kind='alert' AND status='' AND expires IS NOT NULL AND {wher}");
        let rows = self.q(&format!("SELECT id, nid FROM msgs WHERE {cond}"), args.clone());
        if rows.is_empty() {
            return 0;
        }
        self.x(&format!("UPDATE msgs SET read=1, status='settled' WHERE {cond}"), args);
        self.changed();
        if clear {
            let nids: Vec<String> = rows.iter().map(|r| r.os("nid").map(String::from).unwrap_or_else(|| format!("msg-{}", r.i("id")))).collect();
            self.notify("clear", "", "", json!({"nids": nids}));
        }
        rows.len()
    }

    /// 보낸 쪽이 '기다림이 끝났어요' 라고 알림.
    pub fn msg_settle(&self, agent: &str, nid: &str) -> usize {
        self.settle("agent=? AND nid=?", (agent, nid), true)
    }

    /// 기한이 지난 물음을 닫는다(1분마다).
    pub fn expire_msgs(&self) {
        if self.x("UPDATE msgs SET status='expired' WHERE status='waiting' AND expires IS NOT NULL AND expires<?", [now()]) > 0 {
            self.changed();
        }
        self.settle("expires<?", [now()], true);
    }

    pub fn msg_public(&self, r: &Row) -> Value {
        let incoming = r.s("dir") == "in";
        let mut d = json!({
            "id": r.i("id"), "agent": r.s("agent"), "from": if incoming { "agent" } else { "me" }, "kind": r.s("kind"),
            "text": r.s("text"), "at": hm(r.f("at")), "day": day(r.f("at")),
        });
        if incoming && r.b("options") {
            d["options"] = r.json("options");
        }
        if r.b("reply_to") {
            d["reply_to"] = r.v("reply_to").clone();
        }
        match r.s("status") {
            "waiting" if r.of("expires").is_some_and(|e| now() >= e) => d["status"] = json!("expired"),
            "waiting" => d["waiting"] = json!(true),
            "" => {}
            s => d["status"] = json!(s),
        }
        if incoming && !r.b("read") {
            d["unread"] = json!(true);
        }
        if r.json("card").is_object() {
            d["card"] = r.json("card");
        }
        if r.b("quiet") {
            d["quiet"] = json!(true);
        }
        if incoming {
            d["level"] = json!(msg_level(r.s("kind"), d["waiting"] == true, r.b("quiet"), r.oi("level")));
            d["nid"] = json!(r.os("nid").map(String::from).unwrap_or_else(|| format!("msg-{}", r.i("id"))));
            let (page, to) = r.os("open").map_or((None, None), |o| if o.starts_with('/') { (Some(o), None) } else { (None, Some(o)) });
            d["to"] = json!(to.map(String::from).unwrap_or_else(|| format!("msg:{}", r.i("id"))));
            if let Some(page) = page {
                d["page"] = json!(page);
            }
        }
        d
    }

    pub fn msg_list(&self, n: i64, agent: Option<&str>) -> Vec<Value> {
        let mut rows = match agent {
            Some(a) => self.q("SELECT * FROM msgs WHERE agent=? ORDER BY id DESC LIMIT ?", (a, n)),
            None => self.q("SELECT * FROM msgs ORDER BY id DESC LIMIT ?", [n]),
        };
        rows.reverse();
        rows.iter().map(|r| self.msg_public(r)).collect()
    }

    pub fn agent_list(&self) -> Vec<Value> {
        let at = now();
        self.q(
            "SELECT a.*, COALESCE(SUM(m.read=0),0) unread, COALESCE(SUM(m.status='waiting'),0) waiting, MAX(m.at) last FROM agents a \
             LEFT JOIN msgs m ON m.agent=a.id AND m.dir='in' GROUP BY a.id ORDER BY a.created",
            [],
        )
        .iter()
        .map(|a| {
            let mut d = json!({
                "id": a.s("id"), "label": a.os("label").unwrap_or(a.s("id")), "unread": a.i("unread"), "waiting": a.i("waiting"),
                "online": a.b("seen") && at - a.f("seen") < 120.0,
            });
            if let Some(t) = a.of("last") {
                d["last"] = json!(fmt("%Y-%m-%d %H:%M", t));
            }
            if a.json("commands").is_array() {
                d["commands"] = a.json("commands");
            }
            if a.f("typing") > at {
                d["typing"] = json!(true);
            }
            d
        })
        .collect()
    }

    // ---- 오늘 자료: 에이전트마다 하루 한 덩어리. 같은 날 다시 보내면 바뀐다.
    pub fn today_put(&self, agent: &str, day_: &str, data: &Value, label: Option<&str>) {
        self.agent_touch(agent, label);
        self.x("INSERT OR REPLACE INTO today(agent,day,data,at) VALUES(?,?,?,?)", (agent, day_, data.to_string(), now()));
        self.x("DELETE FROM today WHERE day<?", [day(now() - 8.0 * 86400.0)]);
        self.emit("today", json!({"agent": agent, "day": day_}));
        self.changed();
    }

    pub fn today_get(&self, day_: Option<&str>) -> Value {
        let day_ = day_.map(String::from).unwrap_or_else(today);
        let agents: Vec<Value> = self
            .q("SELECT * FROM today WHERE day=? ORDER BY agent", [&day_])
            .iter()
            .filter_map(|r| {
                let mut d = r.json("data");
                let m = d.as_object_mut()?;
                m.insert("agent".into(), json!(r.s("agent")));
                m.insert("label".into(), json!(self.agent_label(r.s("agent"))));
                m.insert("at".into(), json!(hm(r.f("at"))));
                Some(d)
            })
            .collect();
        json!({"day": day_, "agents": agents})
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::store::tools::memory_store;

    #[test]
    fn a_letter_knows_where_its_notice_opens() {
        let s = memory_store();
        let shown = |open: Option<&str>| {
            let id = s.msg_send(NewMsg { agent: "plop".into(), text: "글".into(), open: open.map(String::from), ..Default::default() });
            let m = s.msg_list(1, None).remove(0);
            (m["to"] == format!("msg:{id}"), m["to"].clone(), m["page"].clone())
        };
        assert!(shown(None).0, "정한 자리가 없으면 그 글");
        assert_eq!(shown(Some("memo:m5")), (false, json!("memo:m5"), Value::Null));
        let (own, _, page) = shown(Some("/evolve/page#e3"));
        assert_eq!((own, page), (true, json!("/evolve/page#e3")), "화면 주소는 그 글에서 더 볼 것이다");
    }

    #[test]
    fn a_question_takes_one_answer() {
        let s = memory_store();
        let q = s.msg_send(NewMsg {
            agent: "home".into(),
            text: "불을 끌까요?".into(),
            kind: "ask".into(),
            options: json!(["네", "아니요"]),
            ..Default::default()
        });
        assert_eq!(s.msg_answer(q, 0.0)["status"], "pending");
        assert!(s.msg_reply("home", "네", Some(q), json!(0)).is_some());
        assert!(s.msg_reply("home", "아니요", Some(q), json!(1)).is_none());
        let a = s.msg_answer(q, 0.0);
        assert_eq!((&a["status"], &a["text"], &a["option"]), (&json!("answered"), &json!("네"), &json!(0)));
        assert_eq!(s.agent_list()[0]["waiting"], 0);
    }

    #[test]
    fn levels() {
        assert_eq!(msg_level("ask", true, false, None), 1);
        assert_eq!(msg_level("alert", false, false, None), 3);
        assert_eq!(msg_level("report", false, true, None), 5);
        assert_eq!(msg_level("info", false, false, None), NEWS);
    }
}
