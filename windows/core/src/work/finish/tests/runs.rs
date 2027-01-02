//! 만들고, 확인하고, 고치고, 맺는 길.
use super::super::fine;
use super::*;

#[test]
fn a_job_that_works_at_once_is_made_looked_at_by_two_and_closed() {
    let early: Arc<Mutex<Vec<Value>>> = Arc::default();
    let seen = early.clone();
    let make = |t: &mut Turn<'_>| {
        if t.said.closing() {
            return done("장바구니 화면을 만들었어요.\n요약: 다 했어요\n확인할 것: 폰에서 봐 주세요. | drafts/cart.html | 없음 | 없음\n다음: 없음");
        }
        t.write("cart", "1판");
        (t.on)(Event::Text("장바구니를 만들었어요.".into()));
        done("먼저 살펴볼게요.\n\n장바구니를 만들었어요.")
    };
    let look = move |t: &mut Turn<'_>| {
        seen.lock().push(json!({"cwd": t.said.cwd, "there": t.said.cwd.is_dir()}));
        until(2.0, || seen.lock().len() == 3); // 화면을 본 뒤에 끝낸다
        t.judge(Eye::default())
    };
    let s =
        Stage::new(Cast {
            make: Box::new(make), look: Box::new(look), more: Box::new(|_| found(&["빈 장바구니에서 안내가 보인다"], None)), ..Cast::default()
        });
    let id = s.add("장바구니 화면 만들어 줘", &["담은 물건이 보인다"]);
    s.d.start();
    assert!(until(10.0, || early.lock().len() == 2));
    let (j, seen) = (s.job(id), s.d.app.store.job_public(&s.job(id)));
    assert_eq!((j.s("status"), &seen["finish"]["do"], j.json("report")["early"].as_str()), ("running", &json!("look"), Some("check")));
    assert!(j.s("summary").starts_with("장바구니를 만들었어요"), "하면서 한 말은 먼저 보이지 않는다: {}", j.s("summary"));
    assert_eq!(s.card(id)["say"], "다른 AI 가 직접 해 보고 있어요");
    early.lock().push(Value::Null);
    let j = s.end(id);
    assert_eq!((j.s("status"), s.did(id)), ("done", ["make", "look", "finish"].map(String::from).to_vec()));
    let (makes, looks) = (s.makes(), s.looks());
    assert_eq!((makes.len(), looks.len(), s.of(Kind::More).len()), (2, 2, 1));
    let (first, last) = (&makes[0], &makes[1]);
    assert_eq!((first.engine, first.model.as_str(), first.effort.as_str()), ("claude", "opus", "high"));
    assert!(first.prompt.contains("[완주]") && first.prompt.contains("담은 물건이 보인다"), "{}", first.prompt);
    assert_eq!(first.tools, crate::engines::Tools::All);
    assert_eq!(last.tools, crate::engines::Tools::None);
    assert!(last.system.chars().count() < 300 && !last.system.contains("[일하는 법]"));
    assert!(!format!("{}{}", first.system, first.prompt).contains("더 알아둘 것"), "답의 꼴은 마지막에 준다");
    assert!(last.resume.is_some() && last.prompt.contains("요약:") && last.prompt.contains("모두 통과했다"), "{}", last.prompt);

    let mut who: Vec<(&str, &str)> = looks.iter().map(|l| (l.engine, l.model.as_str())).collect();
    who.sort_unstable();
    assert_eq!(who, [("codex", "gpt-6.2-sol"), ("gemini", "gemini-4-neon-medium")], "만든 AI 와 다른 회사 둘이, 이름에 노력을 적는 모델은 가운데로");
    for l in &looks {
        assert!(!l.prompt.contains("장바구니를 만들었어요"), "만든 AI 의 설명은 주지 않는다: {}", l.prompt);
        assert!(l.crits().len() == 3 && l.prompt.contains("cart.html"), "{:?}", l.crits());
        assert!(l.cwd.starts_with(trial::place(id)) && !l.cwd.exists(), "다 본 자리는 남지 않는다");
    }
    assert!(looks[0].cwd != looks[1].cwd && looks.iter().filter(|l| l.prompt.contains("[맡은 눈]")).count() == 1);
    assert!(early.lock()[..2].iter().all(|e| e["there"] == true));

    let text = j.s("result_text");
    assert!(text.contains("검토:") && text.contains("기준 3개 중 통과 3"), "{text}");
    assert!(!text.contains("확인할 것:") && text.contains("\n다음: 없음\n"), "모두 해 봤으면 사용자에게 또 봐 달라고 하지 않는다: {text}");
    let card = s.card(id);
    assert_eq!((&card["state"], &card["ok"], &card["all"], &card["acts"]), (&json!("done"), &json!(3), &json!(3), &json!([])));
    assert_eq!((&card["rows"][0]["text"], &card["rows"][1]["how"]), (&json!("하신 말씀 그대로"), &json!("직접 눌러 보니 돼요")));
    assert_eq!(s.d.app.store.job_public(&j)["finish"]["ok"], 3);
    assert_eq!(s.plan(id), ["", "look", "end"]);
    assert!(j.v("plan").as_array().unwrap().iter().all(|p| p["s"] == "d"), "{}", j.v("plan"));
}

#[test]
fn what_does_not_work_is_fixed_in_the_same_talk_and_looked_at_again() {
    let look = |t: &mut Turn<'_>| match read("fix").as_str() {
        "1판" => t.judge(Eye { bad: &[(2, "담기를 눌러도 목록이 비어요")], better: &["글씨가 작아 읽기 어려워요"], ..Eye::default() }),
        _ => t.judge(Eye { better: &["줄 사이를 띄우면 좋아요"], ..Eye::default() }),
    };
    let s = Stage::new(Cast { make: maker("fix"), look: Box::new(look), ..Cast::default() });
    let j = s.run("장바구니 화면 만들어 줘", &["담은 물건이 보인다"]);
    let id = j.i("id");
    assert_eq!((j.s("status"), s.did(id)), ("done", ["make", "look", "fix", "look", "finish"].map(String::from).to_vec()));
    let (makes, looks) = (s.makes(), s.looks());
    let fix = &makes[1].prompt;
    assert!(makes[1].resume.is_some() && fix.contains("담기를 눌러도 목록이 비어요") && !fix.split("2. ").next().unwrap().contains("1. "), "{fix}");
    assert!(fix.contains("글씨가 작아 읽기 어려워요") && !makes.iter().any(|m| m.prompt.contains("줄 사이를 띄우면")), "더 나아질 것은 고칠 때 함께 맡긴다");
    assert_eq!(looks.iter().map(|l| l.crits().len()).collect::<Vec<_>>(), [2, 2, 2, 2], "고친 뒤에는 안 됐던 것과 되던 것을 둘이 한 번에 본다");
    assert!(looks[2].prompt.contains("[고친 뒤 다시 볼 것]") && looks[2].prompt.contains("목록이 비어요"));
    assert!(j.s("result_text").contains("수정 후 다시 확인"), "{}", j.s("result_text"));
    assert_eq!(s.plan(id), ["", "look", "fix", "end"]);
}

#[test]
fn when_fixing_gets_nowhere_another_way_is_tried_and_then_it_stops_at_the_best() {
    let make = |t: &mut Turn<'_>| {
        if t.said.closing() {
            return done("일부만 됐어요.\n요약: 화면은 되고 저장은 아직 안 돼요\n못 한 것: 저장이 안 돼요\n파일: 없음");
        }
        t.write("stuck", &format!("{}판", t.said.n));
        done(&format!("{}번째로 고쳤어요.", t.said.n))
    };
    let look = |t: &mut Turn<'_>| t.judge(Eye { bad: &[(3, "다시 열면 비어요")], ..Eye::default() });
    let s = Stage::new(Cast { make: Box::new(make), look: Box::new(look), ..Cast::default() });
    let j = s.run("장바구니 화면 만들어 줘", &["담은 물건이 보인다", "다시 열어도 남아 있다"]);
    let id = j.i("id");
    assert_eq!((j.s("status"), s.state(id).as_str()), ("done", "stuck"));
    assert_eq!(s.did(id).iter().filter(|d| *d == "fix").count(), 3, "세 번 고치고 멈춘다: {:?}", s.did(id));
    let ways: Vec<Said> = s.makes().into_iter().filter(|m| m.prompt.contains("아직 안 된다")).collect();
    assert_eq!(
        ways.iter().map(|w| (w.engine != "claude", w.resume.is_some())).collect::<Vec<_>>(),
        [(false, true), (false, false), (true, false)],
        "같은 대화, 새 대화, 다른 AI"
    );
    assert!(
        ways[1].prompt.contains("[다른 길]") && ways[1].prompt.contains("2번째로 고쳤어요") && ways[1].effort == "xhigh",
        "{} {}",
        ways[1].effort,
        ways[1].prompt
    );
    assert_eq!(read("stuck"), "1판", "가장 좋았던 첫 판으로 돌아온다");
    let last = s.makes().last().unwrap().prompt.clone();
    assert!(last.contains("다시 열면 비어요") && last.contains("못 한 것"), "안 된 것을 숨기지 않는다: {last}");
    assert!(j.s("result_text").contains("고칠 것이 남았어요"), "{}", j.s("result_text"));
}

#[test]
fn a_fix_that_breaks_something_else_is_put_back_before_the_next() {
    let make = |t: &mut Turn<'_>| match (t.said.closing(), t.said.n) {
        (false, n @ 1..=3) => {
            t.write("better", ["가", "나", "다"][n - 1]);
            done("했어요.")
        }
        _ => done(&format!("다 됐어요.{END}")),
    };
    let look = |t: &mut Turn<'_>| {
        let bad: Vec<(usize, &str)> = match read("better").as_str() {
            "가" => vec![(3, "안 돼요")],
            "나" => vec![(2, "안 돼요"), (3, "안 돼요")],
            _ => vec![],
        };
        t.judge(Eye { bad: &bad, ..Eye::default() })
    };
    let s = Stage::new(Cast { make: Box::new(make), look: Box::new(look), ..Cast::default() });
    let j = s.run("장바구니 화면 만들어 줘", &["담은 물건이 보인다", "다시 열어도 남아 있다"]);
    let id = j.i("id");
    assert_eq!((j.s("status"), s.state(id).as_str(), read("better").as_str()), ("done", "done", "다"));
    let puts: Vec<i64> = s.log(id).iter().filter(|e| e["t"] == "put").map(|e| int(&e["ver"])).collect();
    assert!(puts == [1] && s.makes()[2].prompt.contains("[되돌림]"), "{puts:?} {}", s.makes()[2].prompt);
}

#[test]
fn when_the_two_disagree_a_third_settles_only_that() {
    let make = |t: &mut Turn<'_>| {
        if t.said.closing() {
            done(&format!("다 됐어요.{END}"))
        } else {
            t.write("split", "1판");
            done("만들었어요.")
        }
    };
    let look =
        |t: &mut Turn<'_>| if t.said.n == 1 { t.judge(Eye { bad: &[(2, "한 번은 안 보였어요")], ..Eye::default() }) } else { t.judge(Eye::default()) };
    let s = Stage::new(Cast { make: Box::new(make), look: Box::new(look), ..Cast::default() });
    let id = s.run("장바구니 화면 만들어 줘", &["담은 물건이 보인다"]).i("id");
    assert_eq!((s.state(id).as_str(), s.did(id)), ("done", ["make", "look", "look", "finish"].map(String::from).to_vec()));
    let looks = s.looks();
    assert!(looks.len() == 3 && looks[2].crits().keys().eq([&2]) && looks[2].prompt.contains("[다시 해 볼 것]"), "{}", looks[2].prompt);
}

#[test]
fn what_only_a_person_can_see_is_left_to_the_person() {
    let make = |t: &mut Turn<'_>| {
        if t.said.closing() {
            return done("됐어요.\n요약: 됐어요\n확인할 것: 폰에서 눌러 보세요\n파일: 없음");
        }
        t.write("human", "1판");
        done("만들었어요.")
    };
    let look = |t: &mut Turn<'_>| t.judge(Eye { unsure: &[2], ..Eye::default() });
    let s = Stage::new(Cast { make: Box::new(make), look: Box::new(look), ..Cast::default() });
    let j = s.run("장바구니 화면 만들어 줘", &["폰에서 손맛이 좋다"]);
    let id = j.i("id");
    let card = s.card(id);
    assert_eq!(
        (&card["state"], &card["rows"][0]["mark"], &card["rows"][1]["mark"], &card["sum"]),
        (&json!("left"), &json!("pass"), &json!("human"), &json!("2개 중 1개 통과 · 1개는 직접 봐 주세요"))
    );
    assert!(j.s("result_text").contains("\n확인할 것: 폰에서 눌러 보세요\n"), "{}", j.s("result_text"));
    let last = s.makes().last().unwrap().prompt.clone();
    assert!(last.contains("사용자만 볼 수 있는 것") && last.contains("폰에서 손맛이 좋다"), "{last}");
    assert_eq!(s.looks().len(), 2, "같은 판을 두 대화가 직접 봤다. 확인 불가만으로 세 번째 대화에 또 맡기지 않는다");
    // 보고 좋다고 하시면 AI 를 더 부르지 않고 완주가 된다
    let calls = s.said.lock().len();
    let call = &card["acts"][0]["call"];
    assert_eq!(call["path"], format!("/jobs/{id}/finish"));
    assert_eq!(call["body"], json!({"act":"fine","ver":card["ver"],"no":2,"rev":s.log(id).len()}));
    assert_eq!(s.post(id, "finish", json!({"act": "fine"})).0, 200); // 예전 앱의 첫 판 단일 항목
    fine(&s.d.app, id).unwrap();
    assert_eq!((s.state(id).as_str(), &s.card(id)["sum"], s.said.lock().len()), ("done", &json!("완주 · 2개 모두 통과"), calls));
}

#[test]
fn a_pass_without_a_trace_of_trying_is_not_a_pass() {
    let make = |t: &mut Turn<'_>| {
        if t.said.closing() {
            done(&format!("됐어요.{END}"))
        } else {
            t.write("noproof", "1판");
            done("만들었어요.")
        }
    };
    let look = |t: &mut Turn<'_>| if t.said.n <= 2 { done(&rows(&t.said, Eye::default())) } else { t.judge(Eye::default()) };
    let s = Stage::new(Cast { make: Box::new(make), look: Box::new(look), ..Cast::default() });
    let j = s.run("장바구니 화면 만들어 줘", &["담은 물건이 보인다"]);
    assert!(j.s("status") == "done" && s.looks().len() >= 3, "{:?}", s.did(j.i("id")));
}

#[test]
fn it_is_polished_once_and_put_back_if_that_breaks_it() {
    for breaks in [false, true] {
        let look = move |t: &mut Turn<'_>| match read("polish").as_str() {
            "2판" if breaks => t.judge(Eye { bad: &[(2, "다듬다가 사라졌어요")], ..Eye::default() }),
            _ => t.judge(Eye { better: &["글씨가 작아 읽기 어려워요"], ..Eye::default() }),
        };
        let s = Stage::new(Cast { make: maker("polish"), look: Box::new(look), ..Cast::default() });
        let id = s.run("장바구니 화면 만들어 줘", &["담은 물건이 보인다"]).i("id");
        let did = s.did(id);
        assert!(did.iter().filter(|d| *d == "polish").count() == 1 && !did.contains(&"fix".into()), "{did:?}");
        assert_eq!((read("polish").as_str(), s.state(id).as_str()), (if breaks { "1판" } else { "2판" }, "done"));
        let looks = s.looks();
        assert!(looks.len() == 3 && looks[2].crits().len() == 2, "다듬은 뒤에는 한 명이 모두 다시 본다");
        assert!(
            looks[2].prompt.contains("[다듬은 뒤]") && looks[2].prompt.contains("글씨가 작아") && !looks[..2].iter().any(|l| l.prompt.contains("[다듬은 뒤]"))
        );
    }
}

#[test]
fn a_letter_that_was_looked_at_becomes_the_answer_word_for_word() {
    const LETTER: &str = "학부모님께\n\n현장학습을 알려 드립니다. 날짜는 5월 3일입니다.";
    let make = |t: &mut Turn<'_>| done(if t.said.closing() { "요약: 안내문을 썼어요\n파일: 없음" } else { LETTER });
    let s = Stage::new(Cast { make: Box::new(make), ..Cast::default() });
    let j = s.run("현장학습 안내문 써 줘", &["날짜가 들어 있다"]);
    assert!(j.s("result_text").starts_with(&format!("{LETTER}\n\n요약: 안내문을 썼어요")), "{}", j.s("result_text"));
    assert!(s.looks().iter().all(|l| l.prompt.contains("결과.md")), "확인하는 AI 는 글을 파일로 받는다");
}

#[test]
fn asked_for_several_the_rows_to_pick_from_stay_in_the_answer() {
    const ROWS: &str = "시안: A | 밝은 안 | 흰 바탕 | drafts/pa.html\n시안: B | 어두운 안 | 검은 바탕 | drafts/pb.html";
    let make = |t: &mut Turn<'_>| {
        if t.said.closing() || t.said.n > 2 {
            return done(&format!("초대장 두 가지를 만들었어요.{END}"));
        }
        t.write("pa", "A");
        t.write("pb", "B");
        done(&format!("두 가지를 만들었어요.\n{ROWS}"))
    };
    let s = Stage::new(Cast { make: Box::new(make), ..Cast::default() });
    let id = s.run("생일 초대장 시안 두 개 만들어 줘", &["이름이 들어 있다"]).i("id");
    let picks = |id: i64| crate::result::lines::raw(s.job(id).s("result_text"), "시안").len();
    assert_eq!(picks(id), 2, "{}", s.job(id).s("result_text"));
    s.d.app.store.set(&format!("drafts:{id}"), json!({"state": "picked", "items": [{"key": "A", "name": "밝은 안"}]}));
    s.d.app.store.requeue_followup(&s.job(id), "A 안으로 마무리해 줘", None, json!({}));
    s.free(id);
    assert_eq!((s.end(id).s("status"), picks(id)), ("done", 0), "고르신 뒤에는 다시 붙이지 않는다");
}

#[test]
fn new_words_after_the_end_become_a_criterion_and_are_done_at_once() {
    let s = Stage::new(Cast { make: maker("words"), ..Cast::default() });
    let id = s.run("장바구니 화면 만들어 줘", &["담은 물건이 보인다"]).i("id");
    let (n, calls) = (s.log(id).len(), s.said.lock().len());
    s.d.app.store.requeue_followup(&s.job(id), "합계도 보여 줘", None, json!({}));
    s.free(id);
    assert_eq!(s.end(id).s("status"), "done");
    let new = s.log(id).split_off(n);
    assert!(new[0]["t"] == "say" && new[0]["text"].to_string().contains("합계도 보여 줘"), "{:?}", &new[..2]);
    assert_eq!(new.iter().find(|e| e["t"] == "begin").unwrap()["do"], "fix");
    let said = s.said.lock().split_off(calls);
    assert!(said.iter().find(|s| s.kind == Kind::Make).unwrap().prompt.contains("합계도 보여 줘"));
    assert!(said.iter().any(|s| s.kind == Kind::Look && s.crits().values().any(|c| c.contains("합계도 보여 줘"))), "확인하는 AI 는 새 말씀까지 본다");
}

#[test]
fn a_result_that_is_already_there_is_only_looked_at() {
    let s = Stage::new(Cast { make: maker("have"), ..Cast::default() });
    let id = s.add("장바구니 화면 만들어 줘", &["담은 물건이 보인다"]);
    write("have", "1판");
    let store = &s.d.app.store;
    store.update_job(id, json!({"engine": "claude", "model": "sonnet", "report": {"head": "만들었어요"}, "result_text": "만들었어요.\n요약: 만들었어요\n파일: drafts/have.html"}));
    store.x("INSERT INTO tool_calls(job_id,tool,file_path,started) VALUES(?,'Write',?,?)", (id, page("have").to_string_lossy(), now()));
    store.x("INSERT INTO mine(title,status,kind,job_id) VALUES('폰에서 보기','open','check',?)", [id]);
    s.d.start();
    let j = s.end(id);
    assert_eq!((j.s("status"), s.did(id), s.makes().len()), ("done", ["look", "finish"].map(String::from).to_vec(), 0));
    assert!(j.s("result_text").starts_with("만들었어요."), "모두 통과면 있던 답을 그대로 둔다: {}", j.s("result_text"));
    assert_eq!(store.one("SELECT status FROM mine WHERE job_id=?", [id]).unwrap().s("status"), "dropped", "앞서 봐 달라고 해 둔 것은 거둔다");
}

#[test]
fn repeated_small_failures_are_checked_first_but_all_criteria_must_pass_on_the_last_version() {
    let look = |t: &mut Turn<'_>| match read("focus").as_str() {
        "1판" | "2판" => t.judge(Eye { bad: &[(2, "수량을 바꿔도 합계가 같아요")], ..Eye::default() }),
        _ => t.judge(Eye::default()),
    };
    let s = Stage::new(Cast { make: maker("focus"), look: Box::new(look), ..Cast::default() });
    let j = s.run("장바구니 화면 만들어 줘", &["합계가 바로 바뀐다", "글씨가 겹치지 않는다", "품절된 물건은 회색이다"]);
    let id = j.i("id");
    assert_eq!(j.s("status"), "done", "{}", s.d.notes(id));
    let checks: Vec<_> = s.log(id).into_iter().filter(|e| e["t"] == "begin" && e["do"] == "look").collect();
    assert_eq!(checks.len(), 4, "{checks:?}");
    assert_eq!(checks[2]["phase"], "retry");
    assert_eq!(checks[2]["arg"].as_array().unwrap().len(), 1);
    assert_eq!(checks[2]["ai"], 1);
    assert_eq!(checks[3]["phase"], "regression");
    assert_eq!(checks[3]["arg"].as_array().unwrap().len(), 4);
    assert_eq!(checks[3]["ai"], 2);
    let asks = s.looks();
    assert_eq!(asks[4].crits().len(), 1);
    assert_eq!(asks[4].crits()[&2], "합계가 바로 바뀐다");
    assert!(asks[5..].iter().all(|t| t.crits().len() == 4));
}

#[test]
fn each_device_check_is_answered_once_and_only_the_one_that_failed_is_reopened() {
    let look = |t: &mut Turn<'_>| t.judge(Eye { unsure: &[2, 3], ..Eye::default() });
    let s = Stage::new(Cast { make: maker("phone"), look: Box::new(look), ..Cast::default() });
    let id = s.run("폰에서 동작하는 저장 단추를 만들어 줘", &["누르면 짧게 울린다", "손으로 진동을 느낀다"]).i("id");
    let a = s.card(id);
    let button = |v: &Value, i: usize, n: usize| v["rows"][i]["acts"][n]["call"]["body"].clone();
    let first = button(&a, 1, 0);
    let old = button(&a, 2, 0);
    assert_eq!((a["state"].as_str(), first["no"].as_u64(), old["no"].as_u64()), (Some("left"), Some(2), Some(3)), "{a}");
    assert!(a["acts"].as_array().unwrap().is_empty());
    let calls = s.said.lock().len();
    assert_eq!(s.post(id, "finish", json!({"act":"fine"})).0, 409, "두 항목 모두를 통과시킬 수 없다");
    let s = s.reboot();
    let ack = s.post(id, "finish", first.clone());
    assert_eq!(ack.0, 200, "{:?}", ack.1);
    assert_eq!(s.post(id, "finish", first).0, 409);
    assert_eq!(s.post(id, "finish", old.clone()).0, 409);
    let b = s.card(id);
    assert_eq!(b["rows"][1]["mark"], "pass", "{b}");
    assert_eq!(b["rows"][2]["mark"], "human");
    assert_eq!(s.said.lock().len(), calls);
    assert_eq!(s.d.app.store.get(&format!("verify:{id}"))["decision"]["state"], "human");
    let repair = b["acts"][1]["call"]["body"].clone();
    assert_eq!(repair["act"], "repair");
    assert_eq!(s.post(id, "finish", repair.clone()).0, 200);
    assert_eq!(s.post(id, "finish", repair).0, 409);
    let s = s.reboot();
    s.d.start();
    assert_eq!(s.end(id).s("status"), "done", "{}", s.d.notes(id));
    let c = s.card(id);
    assert!(c["ver"] != b["ver"] && c["state"] == "left", "{c}");
    assert_eq!(c["all"], 3, "원래 번호에 다시 답한다. 기준을 보태지 않는다. {c}");
    assert_eq!((&c["rows"][1]["mark"], &c["rows"][2]["mark"]), (&json!("pass"), &json!("human")), "{c}");
    assert_eq!(s.post(id, "finish", old).0, 409);
    let messages = s.said.lock()[calls..].to_vec();
    let maker = messages.iter().find(|s| s.kind == Kind::Make && !s.closing()).unwrap();
    assert!(maker.prompt.contains("3번") && maker.prompt.contains("진동") && !maker.prompt.contains("2. 누르면 짧게 울린다"), "{}", maker.prompt);
    assert!(messages.iter().any(|s| s.kind == Kind::Look), "바뀐 판을 다시 시험해야 한다");
    assert_eq!(messages.iter().filter(|s| s.kind == Kind::Make && !s.closing()).count(), 1);
    let n = s.said.lock().len();
    let ack = c["acts"][0]["call"]["body"].clone();
    assert_eq!(s.post(id, "finish", ack).0, 200);
    assert_eq!(s.said.lock().len(), n, "사람의 확인에는 AI를 다시 부르지 않는다");
    assert_eq!(s.d.app.store.get(&format!("verify:{id}"))["decision"]["state"], "pass");
    assert_eq!(s.state(id), "done");
    assert_eq!(s.reboot().state(id), "done");
}

#[test]
fn a_user_cannot_confirm_a_file_that_changed_since_it_was_reviewed() {
    let look = |t: &mut Turn<'_>| t.judge(Eye { unsure: &[2], ..Eye::default() });
    let s = Stage::new(Cast { make: maker("held"), look: Box::new(look), ..Cast::default() });
    let id = s.run("움직임을 확인해 줘", &["폰 진동이 온다"]).i("id");
    let b = s.card(id)["acts"][0]["call"]["body"].clone();
    write("held", "사람이 바꾼 판");
    let res = s.post(id, "finish", b);
    assert_eq!(res.0, 409, "{:?}", res.1);
    assert_eq!(s.state(id), "left");
    assert_eq!(s.d.app.store.get(&format!("verify:{id}"))["decision"]["state"], "human");
    assert_eq!(read("held"), "사람이 바꾼 판");
}

#[test]
fn a_failed_save_never_confirms_a_check_or_requeues_its_repair() {
    let look = |t: &mut Turn<'_>| t.judge(Eye { unsure: &[2], ..Eye::default() });
    let s = Stage::new(Cast { make: maker("pending"), look: Box::new(look), ..Cast::default() });
    let id = s.run("폰에서 확인해 줘", &["손으로 진동을 느낀다"]).i("id");
    let (app, db) = (&s.d.app, &s.d.app.store);
    let kept = super::super::book::kept(app, id).unwrap();
    let n = kept.lock().n;
    let acts = s.card(id)["acts"].clone();
    let fine = acts[0]["call"]["body"].clone();
    let repair = acts[1]["call"]["body"].clone();
    for (table, guard, act) in [("finish_log", format!("new.job_id={id}"), repair), ("kv", format!("new.k='verify:{id}'"), fine.clone())] {
        db.lock()
            .execute_batch(&format!("CREATE TEMP TRIGGER stop_write BEFORE INSERT ON {table} WHEN {guard} BEGIN SELECT RAISE(ABORT,'fixture'); END;"))
            .unwrap();
        let got = s.post(id, "finish", act);
        db.lock().execute_batch("DROP TRIGGER stop_write").unwrap();
        assert_eq!(got.0, 500, "{got:?}");
        assert_eq!(db.n("SELECT MAX(n) FROM finish_log WHERE job_id=?", [id]), n);
        assert_eq!(kept.lock().n, n, "화면에만 통과한 기록이 남으면 안 된다");
        assert_eq!(s.job(id).s("status"), "done");
        assert_eq!(s.state(id), "left");
        assert_eq!(db.get(&format!("verify:{id}"))["decision"]["state"], "human");
    }
    assert_eq!(s.post(id, "finish", fine).0, 200);
    assert_eq!(s.state(id), "done");
}

/// 도구가 없는 마지막 답 도중 다른 곳에서 고친 파일을 예전 판으로 덮으면 안 된다.
#[test]
fn an_edit_while_reporting_is_kept_and_checked_again_before_claiming_success() {
    let make = |t: &mut Turn<'_>| {
        if t.said.closing() {
            assert!(matches!(t.said.tools, crate::engines::Tools::None));
            write("outside", "사람이 고친 결과");
            return done(&format!("처음 결과예요.{END}"));
        }
        t.write("outside", "처음 결과");
        done("저장 단추를 만들었어요.")
    };
    let look = |t: &mut Turn<'_>| {
        let new = read("outside") == "사람이 고친 결과";
        t.judge(if new { Eye { unsure: &[2], ..Eye::default() } } else { Eye::default() })
    };
    let s = Stage::new(Cast { make: Box::new(make), look: Box::new(look), ..Cast::default() });
    let id = s.run("저장 단추를 만들고 확인해 줘", &["터치하면 짧게 울린다"]).i("id");
    assert_eq!(read("outside"), "사람이 고친 결과");
    assert_eq!(s.state(id), "left");
    let c = s.card(id);
    assert_eq!(c["ver"], 2, "{c}");
    assert_eq!(s.looks().len(), 4, "각 판을 독립적으로 두 번씩");
    assert_eq!(s.makes().iter().filter(|m| !m.closing()).count(), 1);
    assert_eq!(s.d.app.store.get(&format!("verify:{id}"))["decision"]["state"], "human");
    let s = s.reboot();
    assert_eq!(s.state(id), "left");
    assert_eq!(s.card(id)["rows"][1]["mark"], "human");
}
