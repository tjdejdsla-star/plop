//! 맡은 일의 박자를 하나씩 해 나간다. 도구마다 다른 것은 말하는 법(Voice)뿐이다.
use super::plop::Plop;
use super::work::{Beat, Play};
use super::Tool;
use plop_core::prelude::*;

/// 도구 하나의 말투.
pub trait Voice {
    fn say(&mut self, text: &str);
    /// 도구를 쓴 것 하나(이름, 넣은 것, 나온 것)
    fn used(&mut self, name: &str, input: &Value, result: &str, ok: bool);
    /// 이 명령을 해도 되는지 제 방식으로 묻는다
    fn may(&mut self, job: i64, command: &str) -> bool;
    fn limit(&mut self);
    fn fail(&mut self, why: &str);
    fn end(&mut self, text: &str);
}

pub fn act(t: &Tool, play: Play, v: &mut dyn Voice) {
    let mut asked = 0;
    let mut end = play.end;
    for beat in play.beats {
        match beat {
            Beat::Say(text) => v.say(&text),
            Beat::Use(name, input, result) => v.used(name, &input, &result, true),
            Beat::Write(path, data) => {
                let done = write_file(&path, &data);
                let why = done.as_ref().err().map(|e| e.to_string()).unwrap_or_default();
                v.used("Write", &json!({"file_path": path}), &why, done.is_ok());
            }
            Beat::Permit(command) => {
                let yes = v.may(play.job, &command);
                v.used("Bash", &json!({"command": command}), if yes { "ok" } else { "denied" }, yes);
                if !yes {
                    end += &t.t("\n못 한 것: 허락하지 않은 설치는 하지 않았어요", "\n못 한 것: Skipped the install you did not allow");
                }
            }
            Beat::Choose(card) => asked = Plop::here().ask_choice(play.job, &card),
            Beat::Rest(sec) => {
                t.hold();
                t.nap(sec);
            }
            Beat::Limit => return v.limit(),
            Beat::Fail(why) => return v.fail(&why),
        }
    }
    if asked > 0 {
        t.nap(6.0); // 바로 고르면 그대로 하고, 아니면 추천대로 해 둔다
        let got = Plop::here().choice(asked);
        if got["status"] == "answered" {
            let said = [st(&got["label"]), st(&got["words"])].into_iter().find(|s| !s.is_empty()).unwrap_or("").to_string();
            end = format!("{}\n\n{end}", t.t("고르신 대로 했어요: ", "Done the way you chose: ") + &said);
        }
    }
    v.end(&end);
}
