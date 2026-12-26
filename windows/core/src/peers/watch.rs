//! 창에서 쓰고 있는 컴퓨터를 지켜보기. 그쪽 소식(/events)을 듣다가 바뀐 것이 있으면 보고 와서, 새로 생긴 내 차례와 결과를 이 컴퓨터의 알림으로 낸다.
//! 붙여만 둔 컴퓨터는 알리지 않는다. 그쪽도 제 화면과 폰에 알리므로 같은 것이 두 번 온다.
use super::{book, road, Seen};
use crate::link::pipe::Pipe;
use crate::prelude::*;
use parking_lot::{Mutex, RwLock};
use std::collections::HashSet;
use std::sync::Arc;
use std::time::Duration;
use tokio::sync::Notify;
use tokio::time::{sleep_until, Instant};

/// {name}: 창에 보이는 컴퓨터. 이 컴퓨터면 비어 있다. 다시 켜도 그 화면으로 연다
const KEY: &str = "peers_shown";
/// 끊긴 뒤 다시 붙어 보는 사이
const AGAIN: Duration = Duration::from_secs(15);
/// 일이 도는 동안에는 소식이 쉬지 않고 온다. 보러 가는 것은 이만큼씩 묶는다
const GATHER: Duration = Duration::from_secs(2);

/// 그 컴퓨터에 새로 생긴 것 하나.
pub struct News {
    /// 그 컴퓨터의 이름
    pub place: String,
    /// 거둘 때 쓰는 이름
    pub nid: String,
    pub thread: i64,
    /// 내 차례인가. 아니면 새 결과
    pub mine: bool,
    pub title: String,
    pub sub: String,
}

/// 듣는 쪽(앱의 알림): 새로 생긴 것들, 거둘 이름들.
type Ear = Arc<dyn Fn(Vec<News>, Vec<String>) + Send + Sync>;

#[derive(Default)]
struct Watch {
    ear: RwLock<Option<Ear>>,
    /// 앞서 본 것. 처음 본 때에 있던 것은 알리지 않는다
    known: Mutex<Option<(String, HashSet<String>)>>,
    turned: Notify,
}

/// 창에 보이는 컴퓨터의 이름. 떼어 낸 것이면 없는 것으로 친다.
pub fn shown(app: &A) -> Option<String> {
    let name = st(&app.store.get(KEY)["name"]).to_string();
    book::all(&app.store).contains_key(&name).then_some(name)
}

/// 창이 이 컴퓨터(None)나 다른 컴퓨터의 화면으로 바뀌었다.
pub fn show(app: &A, name: Option<&str>) {
    if shown(app).as_deref() != name {
        app.store.set(KEY, json!({"name": name}));
        app.of::<Watch>().turned.notify_one();
    }
}

pub fn listen(app: &A, ear: impl Fn(Vec<News>, Vec<String>) + Send + Sync + 'static) {
    *app.of::<Watch>().ear.write() = Some(Arc::new(ear));
}

/// 쓰고 있는 컴퓨터에서 나를 기다리는 것의 수.
pub fn turns(app: &A) -> i64 {
    shown(app).and_then(|n| app.of::<Seen>().all.lock().get(&n).map(|c| int(&c["me"]))).unwrap_or(0)
}

pub fn start(app: &A) {
    app.rt.spawn(follow(app.clone()));
}

async fn follow(app: A) {
    let watch = app.of::<Watch>();
    while !app.closing() {
        let Some(name) = shown(&app) else {
            watch.turned.notified().await;
            continue;
        };
        tokio::select! {
            _ = watch.turned.notified() => continue,
            _ = hear(&app, &name) => {}
        }
        tokio::select! {
            _ = watch.turned.notified() => {}
            _ = tokio::time::sleep(AGAIN) => {}
        }
    }
}

/// 이어져 있는 동안 소식을 듣는다.
async fn hear(app: &A, name: &str) -> Option<()> {
    super::visit(app, name).await;
    let pipe: Arc<Pipe> = road::to(app, name).await.ok()?;
    let headers = Map::from_iter([("accept".to_string(), json!("text/event-stream"))]);
    let mut news = pipe.ask("GET", "/events?part=1", headers, Default::default()).await.ok().filter(|a| a.code == 200)?.body;
    let mut due: Option<Instant> = None;
    loop {
        tokio::select! {
            got = news.next() => {
                let b = got?.ok()?;
                let quiet = b.starts_with(b":") || b.starts_with(b"event: pulse");
                if !quiet && due.is_none() {
                    due = Some(Instant::now() + GATHER);
                }
            }
            _ = sleep_until(due.unwrap_or_else(Instant::now)), if due.is_some() => {
                due = None;
                super::visit(app, name).await;
            }
        }
    }
}

/// 보고 온 것에서 새로 생긴 것과 사라진 것을 알린다.
pub fn seen(app: &A, name: &str, items: &[Value]) {
    if shown(app).as_deref() != Some(name) {
        return;
    }
    let watch = app.of::<Watch>();
    let key = |x: &Value| format!("far-{}-{}", st(&x["phase"]), x["id"]);
    let turns: Vec<&Value> = items.iter().filter(|x| x["phase"] == "me" || x["phase"] == "new").collect();
    let now: HashSet<String> = turns.iter().map(|x| key(x)).collect();
    let was = watch.known.lock().replace((name.into(), now.clone())).filter(|(n, _)| n == name).map(|(_, was)| was);
    let Some(ear) = watch.ear.read().clone() else { return };
    let new = |x: &&&Value| was.as_ref().is_some_and(|w| !w.contains(&key(x)));
    let news = turns.iter().filter(new).map(|x| News {
        place: name.into(),
        nid: key(x),
        thread: int(&x["id"]),
        mine: x["phase"] == "me",
        title: st(&x["title"]).into(),
        sub: st(&x["sub"]).into(),
    });
    let news: Vec<News> = news.collect();
    ear(news, was.iter().flatten().filter(|k| !now.contains(*k)).cloned().collect());
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::link::far::Place;
    use crate::testing::Plop;

    #[test]
    fn only_what_is_new_on_the_computer_in_use_is_told() {
        let p = Plop::new();
        let at = Place { key: [1; 32], room: "r".into(), relay: String::new(), lan: vec![] };
        book::add(p.store(), "여기", "집", &at, &json!("d")).ok().unwrap();
        let told = Arc::new(Mutex::new(vec![]));
        let ear = told.clone();
        listen(&p.app, move |new, gone| ear.lock().push((new.into_iter().map(|n| (n.nid, n.mine)).collect::<Vec<_>>(), gone)));
        let item = |phase: &str, id: i64| json!({"phase": phase, "id": id, "title": "t"});
        seen(&p.app, "집", &[item("me", 1)]);
        assert!(told.lock().is_empty(), "이 컴퓨터를 쓰고 있을 때는 조용하다");
        show(&p.app, Some("집"));
        seen(&p.app, "집", &[item("me", 1), item("run", 2)]);
        seen(&p.app, "집", &[item("new", 2)]);
        assert_eq!(*told.lock(), [(vec![], vec![]), (vec![("far-new-2".into(), false)], vec!["far-me-1".to_string()])]);
        book::drop(p.store(), "집");
        assert_eq!(shown(&p.app), None);
    }
}
