//! 대화에서 부탁한 그림 한 장(server/drawing.py _once). 그림 도구 하나만 쥔 우리 에이전트로 부르고, 그림이 나오면 맺는말은 기다리지 않는다.
use super::*;
use std::path::Path;
use std::time::SystemTime;

/// 알림이 파일보다 조금 먼저 올 때가 있어 이만큼 기다린다.
const LANDING: Duration = Duration::from_secs(4);

impl Agy {
    /// 구독으로만 그린다. API 열쇠로 부르면 그림마다 돈이 든다. 예전 길은 명령 실행까지 쥐고 있어 쓰지 않는다.
    pub(super) fn may_draw(&self) -> bool {
        let paid = set::extra_env(&self.conf).iter().any(|(k, _)| KEYS.contains(&k.as_str()));
        self.has_agent() && !paid && self.program().is_some_and(|p| !p.batch())
    }

    /// 그 대화에서 만든 그림이 놓이는 폴더.
    fn brain(&self, id: &str) -> PathBuf {
        let moved = set::extra_env(&self.conf).into_iter().find(|(k, _)| k == MAKER.profile).map(|(_, v)| PathBuf::from(v));
        let home = moved.or_else(|| set::profile_dir(&self.conf)).unwrap_or_else(conf::home);
        home.join(".gemini").join("antigravity-cli").join("brain").join(Path::new(id).file_name().unwrap_or_default())
    }

    pub(super) fn paint(&self, look: &str, model: &str, limit: Duration, stop: &Stop) -> Result<PathBuf, String> {
        let agent = self.seat_of(DRAW).ok_or("no agent")?;
        let mut cmd = self.command(&self.program().ok_or("no program")?);
        cmd.arg(format!("--print={look}")).args(["--print-timeout", &format!("{}s", limit.as_secs()), "--output-format", "stream-json"]);
        cmd.args(agent).args(if model.is_empty() { vec![] } else { vec!["--model", model] }).current_dir(conf::work_dir());
        let (began, mut read) = (SystemTime::now(), Reader::default());
        let (mut room, mut got, mut said) = (None, None, String::new());
        let ended = cli::run(&mut cmd, "", &|t| t.elapsed() > limit, stop, &mut |line| {
            let next = read.line(line, &mut |ev| match ev {
                Event::Session(id) => room = Some(self.brain(&id)),
                Event::ToolEnd { ok: true, .. } => got = room.as_deref().and_then(|r| landed(r, began)),
                Event::ToolEnd { text, .. } => said = text,
                _ => {}
            });
            if got.is_some() || !said.is_empty() {
                Next::Quit
            } else {
                next
            }
        });
        if said.is_empty() {
            let err = ended.map_or_else(|e| e.to_string(), |e| e.err);
            said = [st(&read.result["error"]), st(&read.result["response"]), &err].join(" ");
        }
        if unknown_agent(&Outcome::failed(Fail::Other, said.clone())) {
            self.agent_off();
        }
        got.ok_or(said)
    }
}

/// 이 뒤로 생긴 그림 가운데 가장 나중 것.
fn landed(room: &Path, since: SystemTime) -> Option<PathBuf> {
    let since = since - Duration::from_secs(1);
    let newest = || {
        let files = std::fs::read_dir(room).ok()?.flatten().map(|e| e.path()).filter(|p| ["jpg", "jpeg", "png", "webp"].contains(&ext(p).as_str()));
        let made = files.filter_map(|p| p.metadata().ok().filter(|m| m.is_file() && m.len() > 0)?.modified().ok().map(|at| (at, p)));
        made.filter(|(at, _)| *at >= since).max().map(|(_, p)| p)
    };
    let end = Instant::now() + LANDING;
    loop {
        let got = newest();
        if got.is_some() || Instant::now() > end {
            return got;
        }
        std::thread::sleep(Duration::from_millis(200));
    }
}
