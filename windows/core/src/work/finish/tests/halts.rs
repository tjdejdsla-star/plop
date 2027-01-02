//! 끊기고, 멈추고, 한도에 닿고, 말씀이 바뀌는 길.
use super::super::super::cancel;
use super::super::super::hold::Why;
use super::super::press::late;
use super::*;

const RAW: &str = "장바구니 화면 만들어 줘";
const CHECK: [&str; 1] = ["담은 물건이 보인다"];

/// 첫 번은 멈출 때까지 매달리고, 그 뒤로는 만들고 맺는 AI.
fn hangs_first(name: &'static str) -> Act {
    Box::new(move |t| match t.said.n {
        _ if t.said.closing() => done(&format!("다 됐어요.{END}")),
        1 => t.hang(),
        n => {
            t.write(name, &format!("{n}판"));
            done("만들었어요.")
        }
    })
}

/// 처음 몇 번은 이렇게 안 되고, 그 뒤로는 만들고 맺는 AI.
fn fails_first(times: usize, name: &'static str, how: fn() -> Outcome) -> Act {
    Box::new(move |t| match t.said.n {
        n if n <= times => how(),
        _ if t.said.closing() => done(&format!("다 됐어요.{END}")),
        _ => {
            t.write(name, "1판");
            done("만들었어요.")
        }
    })
}

fn hold_of(s: &Stage, id: i64) -> Option<Why> {
    Hold::of(&s.job(id)).map(|h| h.why)
}

/// 이 일을 만드는 대화가 n 번 불릴 때까지.
fn made(s: &Stage, n: usize) {
    assert!(until(10.0, || s.makes().len() >= n), "{:?}", s.said.lock().iter().map(|s| (s.kind, s.engine)).collect::<Vec<_>>());
}

#[test]
fn paused_it_stays_in_line_until_told_to_go_on_from_there() {
    let s = Stage::new(Cast { make: hangs_first("pause"), ..Cast::default() });
    let id = s.add(RAW, &CHECK);
    s.d.start();
    made(&s, 1);
    assert_eq!(s.post(id, "pause", json!({})).0, 200);
    s.end(id);
    assert_eq!((s.d.status(id), hold_of(&s, id), s.state(id)), ("queued".into(), Some(Why::User), "paused".into()));
    desk(&s.d.app).ring();
    std::thread::sleep(Duration::from_millis(200));
    assert_eq!(s.makes().len(), 1, "저절로 다시 시작하지 않는다");
    s.post(id, "resume", json!({}));
    assert_eq!(s.end(id).s("status"), "done");
    let again = &s.makes()[1];
    assert!(again.resume.is_some() && again.prompt.contains("끊겼다"), "{}", again.prompt);
    assert_eq!(s.did(id).iter().filter(|d| *d == "make").count(), 1, "만들기를 새로 시작하지 않는다");
}

#[test]
fn it_can_be_ended_with_the_best_so_far() {
    let make = |t: &mut Turn<'_>| match t.said.n {
        _ if t.said.closing() => done("여기까지 됐어요.\n요약: 화면은 됐어요\n못 한 것: 저장\n파일: 없음"),
        1 => {
            t.write("enough", "1판");
            done("만들었어요.")
        }
        _ => {
            t.write("enough", "고치다 만 것");
            t.hang()
        }
    };
    let look = |t: &mut Turn<'_>| t.judge(Eye { bad: &[(2, "눌러 보니 안 돼요")], ..Eye::default() });
    let s = Stage::new(Cast { make: Box::new(make), look: Box::new(look), ..Cast::default() });
    let id = s.add(RAW, &CHECK);
    s.d.start();
    made(&s, 2);
    until(5.0, || read("enough") == "고치다 만 것");
    let ids: Vec<Value> = s.card(id)["acts"].as_array().unwrap().iter().map(|a| a["id"].clone()).collect();
    assert_eq!(ids, ["pause", "enough"]);
    assert_eq!(s.post(id, "finish", json!({"act": "enough"})).0, 200);
    let j = s.end(id);
    assert_eq!((j.s("status"), read("enough").as_str(), s.state(id).as_str()), ("done", "1판", "enough"));
    let last = s.makes().last().unwrap().prompt.clone();
    assert!(last.contains("지금까지 나온 결과로 마치기로") && last.contains("눌러 보니 안 돼요"), "{last}");
    assert_eq!(s.post(id, "finish", json!({"act": "enough"})), (400, json!({"error": "이미 끝맺고 있어요.", "ok": false})));
}

#[test]
fn at_the_time_that_was_said_it_ends_with_what_it_has() {
    let make = |t: &mut Turn<'_>| match t.said.n {
        _ if t.said.closing() => done(&format!("여기까지 됐어요.{END}")),
        1 => {
            t.write("late", "1판");
            done("만들었어요.")
        }
        _ => t.hang(),
    };
    let look = |t: &mut Turn<'_>| t.judge(Eye { bad: &[(2, "안 돼요")], ..Eye::default() });
    let s = Stage::new(Cast { make: Box::new(make), look: Box::new(look), ..Cast::default() });
    let id = s.add("7시까지 장바구니 만들어 줘", &CHECK);
    s.d.start();
    made(&s, 2);
    assert!(!late(&s.d.app, id));
    super::super::book::kept(&s.d.app, id).unwrap().lock().until = Some(now() - 1.0);
    desk(&s.d.app).ring(); // 일꾼이 때를 보고 마친다
    assert_eq!((s.end(id).s("status"), s.state(id).as_str(), read("late").as_str()), ("done", "enough", "1판"));
}

#[test]
fn at_the_limit_a_strong_ai_of_another_maker_takes_over_and_never_a_light_one() {
    let make = |t: &mut Turn<'_>| match t.said.engine {
        "claude" => failed(Fail::Limit, "You've hit your limit · resets 11pm"),
        _ if t.said.closing() => done(&format!("다 됐어요.{END}")),
        _ => {
            t.write("limit", "1판");
            done("이어서 만들었어요.")
        }
    };
    let s = Stage::new(Cast { make: Box::new(make), ..Cast::default() });
    let id = s.run(RAW, &CHECK).i("id");
    let makes = s.makes();
    assert!(s.d.status(id) == "done" && makes[1].engine != "claude" && crate::route::finishes(&makes[1].model), "{} {}", makes[1].engine, makes[1].model);
    assert!(s.looks().iter().all(|l| l.engine != "claude"), "한도에 닿은 AI 는 확인도 맡지 않는다");
    // 모두 쉬면 기다린다
    for name in ["codex", "gemini"] {
        crate::engines::rest(&s.d.app, name, now() + 3600.0, "");
    }
    let calls = s.said.lock().len();
    let id = s.add(RAW, &CHECK);
    desk(&s.d.app).ring();
    std::thread::sleep(Duration::from_millis(300));
    assert_eq!((s.d.status(id).as_str(), s.said.lock().len()), ("queued", calls));
}

#[test]
fn when_only_that_model_is_at_its_limit_another_strong_one_of_the_same_maker_goes_on() {
    let make = |t: &mut Turn<'_>| match t.said.model.as_str() {
        "fable" => failed(Fail::Limit, "You've hit your Fable limit · resets Dec 30"),
        _ if t.said.closing() => done(&format!("다 됐어요.{END}")),
        _ => {
            t.write("model", "1판");
            done("만들었어요.")
        }
    };
    let models: [&[&str]; 3] = [&["fable", "opus", "sonnet"], &["gpt-6.2-sol"], &["gemini-4-neon-high"]];
    let s = Stage::new(Cast { make: Box::new(make), models, ..Cast::default() });
    let id = s.add(RAW, &CHECK);
    s.d.app.store.update_job(id, json!({"want": "claude:fable"}));
    s.d.start();
    assert_eq!(s.end(id).s("status"), "done", "{}", s.d.notes(id));
    assert_eq!(s.makes()[..2].iter().map(|m| m.model.as_str()).collect::<Vec<_>>(), ["fable", "opus"]);
}

#[test]
fn a_picked_ai_at_its_limit_is_waited_for() {
    let how = || failed(Fail::Limit, "You've hit your limit · resets 11pm");
    let s = Stage::new(Cast { make: fails_first(1, "want", how), ..Cast::default() });
    let id = s.add(RAW, &CHECK);
    s.d.app.store.update_job(id, json!({"want": "claude:opus"}));
    s.d.start();
    let j = s.end(id);
    assert_eq!((j.s("status"), s.state(id).as_str(), s.makes().len()), ("queued", "rest", 1), "{}", s.d.notes(id));
    crate::engines::wake(&s.d.app, Some("claude"));
    s.free(id);
    assert_eq!(s.end(id).s("status"), "done");
    assert!(s.makes().iter().all(|m| m.engine == "claude"), "다른 회사로 바꾸지 않는다");
}

#[test]
fn a_short_cut_of_the_net_is_tried_again_by_the_same_ai() {
    let how = || failed(Fail::Down, "fetch failed: ECONNRESET");
    let s = Stage::new(Cast { make: fails_first(2, "net", how), ..Cast::default() });
    let id = s.add(RAW, &CHECK);
    s.d.start();
    for _ in 0..2 {
        s.end(id);
        assert_eq!((hold_of(&s, id), s.state(id).as_str()), (Some(Why::Net), "rest"));
        s.free(id);
    }
    assert_eq!(s.end(id).s("status"), "done", "{}", s.d.notes(id));
    assert!(s.makes().iter().all(|m| m.engine == "claude") && s.did(id).iter().filter(|d| *d == "make").count() == 1);
}

#[test]
fn when_it_keeps_dying_without_a_reason_it_stops_and_says_so() {
    let s = Stage::new(Cast { make: Box::new(|_| failed(Fail::Other, "Segmentation fault")), ..Cast::default() });
    let id = s.run(RAW, &CHECK).i("id");
    let who: Vec<&str> = s.makes().iter().map(|m| m.engine).collect();
    assert!(who.len() == 3 && who[0] == who[1] && who[1] != who[2], "같은 AI 로 두 번, 다른 AI 로 한 번: {who:?}");
    assert_eq!((s.d.status(id).as_str(), hold_of(&s, id), s.state(id).as_str()), ("queued", Some(Why::Broken), "you"));
    assert_eq!(s.card(id)["acts"][0]["id"], "resume");
}

#[test]
fn when_the_old_talk_is_gone_a_new_one_goes_on_with_all_of_it() {
    let make = |t: &mut Turn<'_>| {
        if t.said.resume.as_deref().is_some_and(|r| r == *FIRST.lock()) {
            return failed(Fail::Other, "No conversation found with session ID: x");
        }
        if t.said.closing() {
            return done(&format!("다 됐어요.{END}"));
        }
        let body = format!("{}판", t.said.n);
        t.write("lost", &body);
        done("했어요.")
    };
    static FIRST: Mutex<String> = Mutex::new(String::new());
    let look = |t: &mut Turn<'_>| match read("lost").as_str() {
        "1판" => t.judge(Eye { bad: &[(1, "눌러 보니 안 돼요")], ..Eye::default() }),
        _ => t.judge(Eye::default()),
    };
    let s = Stage::new(Cast { make: Box::new(make), look: Box::new(look), ..Cast::default() });
    let id = s.add(RAW, &CHECK);
    s.d.start();
    assert!(until(10.0, || s.makes().len() == 1 && s.job(id).b("session_id")));
    *FIRST.lock() = s.job(id).s("session_id").into();
    assert_eq!(s.end(id).s("status"), "done", "{}", s.d.notes(id));
    assert!(!s.log(id).iter().any(|e| e["t"] == "fault"), "고장으로 세지 않는다");
    let makes = s.makes();
    let second = makes.iter().filter(|m| m.resume.is_none()).nth(1).unwrap();
    assert_eq!((second.engine, &second.effort), ("claude", &makes[0].effort));
    assert!(second.prompt.contains(RAW) && second.prompt.contains("눌러 보니 안 돼요"), "{}", second.prompt);
}

#[test]
fn going_round_in_circles_is_cut_and_told() {
    let make = |t: &mut Turn<'_>| match t.said.n {
        1 => {
            (0..9).for_each(|_| t.uses("Bash", json!({"command": "npm test"})));
            if t.said.stop.is() {
                failed(Fail::Stopped, "")
            } else {
                done("계속 해 볼게요.")
            }
        }
        _ if t.said.closing() => done(&format!("다 됐어요.{END}")),
        _ => {
            t.write("circle", "1판");
            done("다른 방법으로 했어요.")
        }
    };
    let s = Stage::new(Cast { make: Box::new(make), ..Cast::default() });
    assert_eq!(s.run(RAW, &CHECK).s("status"), "done");
    let second = &s.makes()[1];
    assert!(second.prompt.contains("다섯 번 되풀이") && second.prompt.contains("npm test") && second.resume.is_some(), "{}", second.prompt);
}

#[test]
fn turned_off_and_on_it_goes_on_from_the_step_it_was_at() {
    let look = |t: &mut Turn<'_>| if t.said.n <= 2 { t.hang() } else { t.judge(Eye::default()) };
    let s = Stage::new(Cast { make: maker("restart"), look: Box::new(look), ..Cast::default() });
    let id = s.add(RAW, &CHECK);
    s.d.start();
    assert!(until(10.0, || s.looks().len() == 2));
    let s = s.reboot();
    assert_eq!(s.d.status(id), "queued");
    s.d.start();
    assert_eq!(s.end(id).s("status"), "done", "{}", s.d.notes(id));
    assert_eq!((s.did(id), s.makes().len()), (["make", "look", "finish"].map(String::from).to_vec(), 2), "만들기는 되풀이하지 않는다");
}

#[test]
fn words_sent_while_it_works_join_the_criteria() {
    let s = Stage::new(Cast { make: hangs_first("amend"), ..Cast::default() });
    let id = s.add(RAW, &CHECK);
    s.d.start();
    made(&s, 1);
    assert_eq!(s.post(id, "change", json!({"text": "합계도 보여 줘"})).0, 200);
    until(5.0, || s.makes().len() > 1);
    assert_eq!(s.end(id).s("status"), "done");
    assert!(s.log(id).iter().any(|e| e["t"] == "say" && e["text"].to_string().contains("합계도 보여 줘")), "{:?}", s.log(id));
    assert!(s.looks().iter().any(|l| l.crits().values().any(|c| c.contains("합계도 보여 줘"))));
    let makes: Vec<Said> = s.makes().into_iter().filter(|m| !m.closing()).collect();
    assert!(makes.len() == 2 && makes[1].prompt.contains("합계도 보여 줘"), "{}", makes.len());
}

#[test]
fn giving_up_cuts_both_who_were_looking() {
    let s = Stage::new(Cast { make: maker("cancel"), look: Box::new(|t| t.hang()), ..Cast::default() });
    let id = s.add(RAW, &CHECK);
    s.d.start();
    assert!(until(10.0, || s.looks().len() == 2));
    assert!(cancel(&s.d.app, id));
    assert_eq!(s.end(id).s("status"), "canceled");
    assert!(s.looks().len() == 2 && s.looks().iter().all(|l| l.stop.is()) && !trial::place(id).exists());
}

#[test]
fn a_login_that_ran_out_is_asked_for_once() {
    let s = Stage::new(Cast { make: fails_first(1, "login", || failed(Fail::Login, "Please run /login")), ..Cast::default() });
    let id = s.add(RAW, &CHECK);
    s.d.app.store.update_job(id, json!({"want": "claude:opus"}));
    s.d.start();
    let j = s.end(id);
    let card = s.card(id);
    assert_eq!((j.s("status"), hold_of(&s, id), &card["state"]), ("queued", Some(Why::Login), &json!("you")));
    assert!(st(&card["say"]).contains("로그인"), "{card}");
    assert_eq!(s.d.app.store.q("SELECT id FROM asks WHERE job_id=?", [id]).len(), 1);
    s.free(id);
    assert_eq!(s.end(id).s("status"), "done", "{}", s.d.notes(id));
}

#[test]
fn the_share_kept_for_talking_is_not_spent_on_looking_until_told() {
    let look = |t: &mut Turn<'_>| match read("share").as_str() {
        "1판" => t.judge(Eye { bad: &[(2, "안 돼요")], ..Eye::default() }),
        _ => t.judge(Eye::default()),
    };
    let models: [&[&str]; 3] = [&["opus"], &["gpt-6.1-terra"], &["gemini-4-carbon-low"]]; // 센 모델은 Claude 에만
    let s = Stage::new(Cast { make: maker("share"), look: Box::new(look), models, ..Cast::default() });
    crate::usage::heard(&s.d.app, "claude", &json!({"rateLimitType": "five_hour", "utilization": 85, "resetsAt": now() + 3000.0}));
    let id = s.run(RAW, &CHECK).i("id");
    let card = s.card(id);
    assert_eq!((s.did(id), &card["state"], &card["acts"][0]["id"]), (["make", "look"].map(String::from).to_vec(), &json!("rest"), &json!("resume")), "{card}");
    s.post(id, "resume", json!({}));
    assert_eq!(s.end(id).s("status"), "done", "{}", s.d.notes(id));
}

#[test]
fn without_any_strong_ai_it_is_done_as_an_ordinary_job() {
    let models: [&[&str]; 3] = [&["sonnet"], &["gpt-6.1-terra"], &["gemini-4-carbon-low"]];
    let s = Stage::new(Cast { make: Box::new(|_| done(&format!("만들었어요.{END}"))), models, ..Cast::default() });
    let id = s.run(RAW, &[]).i("id");
    assert!(s.d.status(id) == "done" && s.log(id).is_empty() && s.d.notes(id).contains("일반 작업으로 진행해요"), "{}", s.d.notes(id));
}

#[test]
fn a_completed_witness_survives_only_the_same_question_and_same_output() {
    for change in ["same", "file", "request"] {
        let changed = change != "same";
        let look = |t: &mut Turn<'_>| if t.said.n == 2 { t.hang() } else { t.judge(Eye::default()) };
        let s = Stage::new(Cast { make: maker("witness"), look: Box::new(look), ..Cast::default() });
        let id = s.add(RAW, &CHECK);
        s.d.start();
        assert!(until(10.0, || s.looks().len() == 2 && s.log(id).iter().any(|e| e["t"] == "witness")));
        let s = s.reboot();
        assert_eq!(s.log(id).iter().filter(|e| e["t"] == "hold" && e["why"] == "restart").count(), 1);
        match change {
            "file" => write("witness", "다른 사람이 바꾼 내용"),
            "request" => {
                s.d.app.store.update_job(id, json!({"body":"물건 이름과 함께 가격도 보여 줘"}));
            }
            _ => {}
        }
        s.d.start();
        assert_eq!(s.end(id).s("status"), "done", "{}", s.d.notes(id));
        assert_eq!(s.looks().len(), if changed { 4 } else { 3 }, "바뀌면 둘 다 새로, 그대로면 남은 한 명만");
        let log = s.log(id);
        let decision = log.iter().find(|e| e["t"] == "done" && e["eyes"].is_object()).unwrap();
        let ids = decision["who"].as_array().unwrap();
        assert_eq!(ids.len(), 2);
        assert_ne!(ids[0], ids[1]);
        let original = &log.iter().find(|e| e["t"] == "witness").unwrap()["eye"]["who"];
        assert_eq!(ids.contains(original), !changed);
        if change == "file" {
            assert_eq!(read("witness"), "다른 사람이 바꾼 내용");
            assert_eq!(s.card(id)["ver"], 2);
        }
    }
}

#[test]
fn a_new_request_during_review_is_made_before_reviewing_the_old_version() {
    let look = |t: &mut Turn<'_>| if t.said.n <= 2 { t.hang() } else { t.judge(Eye::default()) };
    let s = Stage::new(Cast { make: maker("change-first"), look: Box::new(look), ..Cast::default() });
    let id = s.add(RAW, &CHECK);
    s.d.start();
    assert!(until(10.0, || s.looks().len() == 2));
    assert_eq!(s.post(id, "change", json!({"text": "합계도 보여 줘"})).0, 200);
    assert_eq!(s.end(id).s("status"), "done", "{}", s.d.notes(id));
    let steps = s.did(id);
    assert_eq!(steps, ["make", "look", "fix", "look", "finish"]);
    assert!(s.makes()[1].prompt.contains("합계도 보여 줘"));
    assert!(s.looks().last().unwrap().crits().values().any(|c| c.contains("합계도 보여 줘")));
}

/// 사용자가 '여기까지'로 멈춘 뒤의 마지막 답에도 파일이 바뀔 수 있다.
#[test]
fn stopping_during_repair_keeps_a_later_edit_without_reusing_a_pass_or_starting_again() {
    let make = |t: &mut Turn<'_>| match t.said.n {
        _ if t.said.closing() => {
            assert!(matches!(t.said.tools, crate::engines::Tools::None));
            write("stopped-edit", "사람이 고친 내용");
            done(&format!("옛 판의 답이에요.{END}"))
        }
        1 => {
            t.write("stopped-edit", "처음");
            done("처음이에요.")
        }
        _ => t.hang(),
    };
    let look = |t: &mut Turn<'_>| t.judge(Eye { bad: &[(2, "안 돼요")], ..Eye::default() });
    let s = Stage::new(Cast { make: Box::new(make), look: Box::new(look), ..Cast::default() });
    let id = s.add(RAW, &CHECK);
    s.d.start();
    made(&s, 2);
    assert_eq!(s.post(id, "finish", json!({"act":"enough"})).0, 200);
    let j = s.end(id);
    assert_eq!(j.s("status"), "done");
    assert_eq!(read("stopped-edit"), "사람이 고친 내용");
    assert_eq!(s.makes().len(), 3);
    assert_eq!(s.looks().len(), 2);
    let s = s.reboot();
    let c = s.card(id);
    assert_eq!(s.state(id), "enough");
    assert_eq!(c["ver"], 2, "{c}");
    assert_eq!(c["ok"], 0);
    assert!(c["rows"].as_array().unwrap().iter().all(|r| r["mark"] == "unknown"), "{c}");
    assert!(!j.s("result_text").contains("옛 판의 답"));
    assert!(j.s("result_text").contains("확인하지 못했어요"), "{}", j.s("result_text"));
    let b = super::super::book::kept(&s.d.app, id).unwrap();
    assert!(b.lock().now().unwrap().snap.same(&super::super::snap::take(&s.d.app, id, "")));
}
