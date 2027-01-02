//! 마지막 카드의 쉬운 말과, 같은 동작인지 견주는 지문. 명령은 글로만 읽고 아무것도 돌리지 않는다.
use super::print::Act;
use super::read::{letter, Step};
use super::words::{self, Card, Line};
use super::*;
use crate::os::proc;
use crate::temp;
use crate::testing::without_english;
use crate::turn::card::MAIL;
use std::process::Command;
use std::time::Duration;

#[cfg(unix)]
mod install;
mod looks;

const SEE: &str = "보기에서 확인해 주세요.";

struct Shop {
    /// 이름이 '책방' 인 저장소
    dir: PathBuf,
}

fn shop() -> Shop {
    let dir = PathBuf::from(crate::permissions::real(&temp::folder("lastask").to_string_lossy())).join("책방");
    std::fs::create_dir_all(&dir).unwrap();
    let s = Shop { dir };
    s.git(&["init", "-q", "-b", "main"]);
    s.git(&["remote", "add", "origin", "https://github.com/me/bookshop.git"]);
    s
}

#[cfg_attr(not(unix), allow(dead_code))]
impl Shop {
    fn git(&self, args: &[&str]) {
        let who = ["-c", "user.name=t", "-c", "user.email=t@example.com"];
        let o = proc::output(Command::new("git").arg("-C").arg(&self.dir).args(who).args(args), None, Duration::from_secs(20)).unwrap();
        assert!(o.ok(), "git {args:?}: {}", o.err);
    }

    fn write(&self, name: &str, text: &str) {
        let p = self.dir.join(name);
        std::fs::create_dir_all(p.parent().unwrap()).unwrap();
        std::fs::write(p, text).unwrap();
    }

    /// 이 폴더로 옮겨 가서 하는 명령. bash 는 따옴표 없는 \ 를 먹으므로 윈도우에서도 / 로 적는다.
    fn here(&self, cmd: &str) -> String {
        format!("cd {} && {cmd}", self.dir.to_string_lossy().replace('\\', "/"))
    }

    fn bash(&self, n: i64, cmd: &str, title: &str) -> Item {
        let cwd = self.dir.to_string_lossy().into_owned();
        Item {
            id: format!("a{n}"),
            tool: "Bash".into(),
            input: json!({"command": cmd}),
            cwd,
            job: 1,
            title: title.into(),
            detail: cmd.into(),
            ..Item::default()
        }
    }

    fn at(&self, n: i64, cmd: &str) -> Item {
        self.bash(n, &self.here(cmd), "명령 실행하기")
    }

    fn mail(&self) -> Item {
        let input = json!({"to": ["kim@example.com"], "cc": ["lee@example.com"], "subject": "독서 모임 안내", "body": "안녕하세요.\n이번 주 금요일에 만나요."});
        Item { tool: "mcp__gmail__send_message".into(), input, out: true, ..self.bash(1, "", "메일 보내기") }
    }

    fn seat(&self) -> Seat {
        Seat {
            job: 1,
            name: "책방".into(),
            origin: self.dir.clone(),
            branch: "b".into(),
            base: "main".into(),
            tip: "x".into(),
            files: vec!["style.css".into()],
            n: 1,
            ..Seat::default()
        }
    }

    fn reads(&self, cmd: &str) -> Option<Vec<Step>> {
        self.bash(1, cmd, "").read()
    }

    fn mark(&self, cmd: &str) -> String {
        Act::new("Bash", &json!({"command": self.here(cmd)}), "/").mark()
    }

    fn heads(&self, cmd: &str) -> Value {
        Act::new("Bash", &json!({"command": self.here(cmd)}), "/").heads(&["side".into()])
    }
}

fn card(rec: &Rec, hand: &[String]) -> (Vec<Line>, Card) {
    let lines = words::lines(rec);
    let c = words::card(rec, &lines, &[], hand);
    (lines, c)
}

fn of(sites: Vec<Seat>, items: Vec<Item>) -> Rec {
    Rec { sites, items, ..Rec::default() }
}

/// 이 카드의 글에 껍질 말과 폴더 주소가 새지 않고, 알림에 나갈 글에 주소와 제목이 없다.
fn clean(s: &Shop, c: &Card) {
    for odd in ["&&", "git ", &*s.dir.to_string_lossy()] {
        assert!(!c.line.contains(odd), "{odd}: {}", c.line);
    }
    for private in ["example.com", "모임", "목록", "비밀"] {
        assert!(!c.ask.contains(private) && !c.say.contains(private), "{private}: {} / {}", c.ask, c.say);
    }
    let named = |t: &str| {
        [("책방", "Books"), ("목록", "list"), ("독서 모임 안내", "Book club"), ("비밀 이야기 닫기", "Close it")]
            .iter()
            .fold(t.to_string(), |t, (a, b)| t.replace(a, b))
    };
    assert_eq!(without_english([&c.ask, &c.yes, c.no, &c.line, &c.say].map(named)), Vec::<String>::new());
}

#[cfg(unix)]
#[test]
fn the_card_says_in_plain_words_what_will_happen() {
    let s = shop();
    let (_, c) = card(&of(vec![s.seat()], vec![]), &[]);
    assert_eq!((c.ask.as_str(), c.yes.as_str(), c.no, c.full), ("책방 변경 내용을 원본에 합칠까요?", "합치기", "변경 내용 버리기", true));
    assert!(c.only.is_empty());
    clean(&s, &c);

    let two = vec![s.at(1, "sh prep.sh && git push origin main:one"), s.at(2, "git push origin main:two")];
    let (lines, c) = card(&of(vec![s.seat()], two), &[]);
    assert_eq!((c.ask.as_str(), c.yes.as_str()), ("책방 변경 내용을 원본에 합치고 GitHub에 올릴까요?", "올리기"));
    for part in ["책방 파일 1개를 원본에", "me/bookshop", "main 코드 버전 내용을 one, two 코드 버전에 올려요.", "책방 폴더의 코드 파일 prep.sh"]
    {
        assert!(c.line.contains(part), "{part}: {}", c.line);
    }
    assert_eq!(lines.iter().map(|l| l.group.as_str()).collect::<Vec<_>>(), ["원본에 합치기", "올리기", "올리기"]);
    assert_eq!(c.only, ["a1", "a2"]);
    assert!(c.detail.contains("git push origin main:one") && c.detail.contains("git push origin main:two"));
    clean(&s, &c);

    let (_, c) = card(&of(vec![], vec![s.bash(1, "git push --force origin main", "GitHub에 올리기")]), &[]);
    assert_eq!((c.ask.as_str(), c.line.matches("사라져요").count()), ("bookshop 저장소를 GitHub에 올릴까요?", 1), "{}", c.line);
    let (_, c) = card(&of(vec![s.seat()], vec![]), &["developer.apple.com 에 로그인하기".into(), "계정 고르기".into()]);
    assert!(c.line.contains("developer.apple.com 로그인은 직접 해 주세요.") && c.line.contains("직접 해 주실 것: 계정 고르기."), "{}", c.line);
    let hold = Hold { id: "h1".into(), q: "옛 자료를 지울까요?".into(), pick: "남겨 두기".into(), does: "그대로 둬요.".into() };
    let (_, c) = card(&Rec { holds: vec![hold], ..Rec::default() }, &[]);
    assert_eq!((c.ask.as_str(), c.yes.as_str(), c.no), ("추천대로 진행할까요?", "진행하기", "하지 않기"));
}

#[cfg(unix)]
#[test]
fn what_is_lost_for_good_is_named() {
    let s = shop();
    let gone = Item { grave: true, ..s.at(1, "rm -rf old/2019-목록.txt old/2020-목록.txt") };
    let (lines, c) = card(&of(vec![s.seat()], vec![gone]), &[]);
    assert_eq!((c.ask.as_str(), c.yes.as_str(), lines[1].grave), ("책방 변경 내용을 원본에 합치고 파일 2개를 지울까요?", "지우기", true));
    for part in ["old/2019-목록.txt", "old/2020-목록.txt", "되돌릴 수 없어요"] {
        assert!(c.line.contains(part), "{part}: {}", c.line);
    }
    clean(&s, &c);
    let many: Vec<String> = (0..9).map(|n| format!("f{n}")).collect();
    assert!(!s.at(1, &format!("rm {}", many.join(" "))).fact().full, "다 적지 못하면 다 드러난 것이 아니다");
    assert!(!s.at(1, "rm old.txt").fact().full, "어느 폴더인지 이름만으로 알 수 없다");
}

#[test]
fn a_mail_shows_who_gets_it_only_inside_the_card() {
    let s = shop();
    let (lines, c) = card(&of(vec![], vec![s.mail()]), &[]);
    assert_eq!((c.ask.as_str(), c.yes.as_str(), c.no, c.label, c.full), ("메일을 보낼까요?", "보내기", "하지 않기", "내용", false));
    for part in ["kim@example.com", "lee@example.com", "독서 모임 안내", &format!("내용 {SEE}")] {
        assert!(c.line.contains(part), "{part}: {}", c.line);
    }
    let body = &lines[0].detail;
    assert!(body.contains("참조: lee@example.com") && body.contains("이번 주 금요일에 만나요.") && !body.contains("[\""), "{body}");
    assert!(c.only.is_empty());
    clean(&s, &c);
    assert!(letter(&json!({"to": "a", "reply_to": "x@example.com"})).contains("답장 받을 주소: x@example.com"), "모르는 칸도 보인다");

    let told = json!({"what": "보내는 계정  a@example.com\n받는 사람  kim@example.com\n제목  안내\n\n본문"});
    let own = |title: &str, input: Value| Item { tool: MAIL.into(), input, redo: "다시 보내기".into(), title: title.into(), ..s.bash(1, "", "") };
    assert_eq!(card(&of(vec![], vec![own("메일 보내기", told)]), &[]).1.yes, "보내기");
    let (_, c) = card(&of(vec![], vec![own("비밀 이야기 닫기", json!({"what": "x"}))]), &[]);
    assert_eq!(c.yes, "실행하기", "단추는 AI 가 쓴 제목을 따르지 않는다");
    assert!(c.line.contains("비밀"));
    clean(&s, &c);
}

#[cfg(unix)]
#[test]
fn a_command_that_cannot_be_read_whole_is_not_guessed_at() {
    let s = shop();
    for odd in [
        "git push origin main; sh a.sh",
        "git push origin main & sh a.sh",
        "git push --all origin",
        "git push origin main | cat",
        "rm -rf old/*",
        "rm -rf $X",
        "rm -rf ~/x",
        "git push --tags origin main",
        "git push origin :main",
        "sh -c 'git push origin main'",
        "A=1 git push origin main",
        "git push origin main\nsh a.sh",
        "sh a.sh > b && rm c",
        "sudo rm a",
        "git push nowhere main",
        "rm -rf a '&&' sh b",
        "rm \"a && b\"",
        "git push origin HEAD",
        "",
    ] {
        assert_eq!(s.reads(&s.here(odd)), None, "{odd}");
    }
    let d = s.dir.display();
    for odd in [
        format!("cd {d}>x && git push origin main"),
        format!("cd {d}/* && rm a"),
        format!("cd - && rm {d}"),
        format!("cd '~/none' && rm {d}"),
        format!("cd {d}/none && rm a"),
    ] {
        assert_eq!(s.reads(&odd), None, "{odd}");
    }
    let dark = vec![s.at(1, "for f in *.zip; do scp \"$f\" web@example.com:/srv/books/; done"), s.at(2, "python3 - <<'X'\nprint('책 고치기')\nX")];
    let (_, c) = card(&of(vec![s.seat()], dark), &[]);
    assert_eq!((c.yes.as_str(), c.full, c.label), ("진행하기", false, "내용"));
    assert!(c.line.contains(&format!("내용 {SEE}")), "{}", c.line);
    assert!(c.detail.contains("scp \"$f\" web@example.com:/srv/books/") && c.detail.contains("print('책 고치기')"), "펼치면 명령이 그대로");
    clean(&s, &c);
    let open = Item { line: "공개 저장소라 누구나 볼 수 있어요.".into(), ..s.at(1, "git push origin main | cat") };
    assert!(card(&of(vec![], vec![open]), &[]).1.line.contains("공개 저장소라"));
    let long = (0..9).map(|n| s.at(n, &format!("git push origin main:a-very-long-branch-name-number-{n}"))).collect();
    let (_, c) = card(&of(vec![], long), &[]);
    assert!(!c.full && c.line.chars().count() <= 240 && c.line.contains(SEE), "{}", c.line);
}

#[cfg(unix)]
#[test]
fn where_a_push_goes_is_read_from_the_settings_of_git() {
    let s = shop();
    let push = || s.reads(&s.here("git push origin main"));
    let to = |steps: Option<Vec<Step>>| match steps.unwrap().remove(0) {
        Step::Push(p) => (p.site, p.repo),
        other => panic!("{other:?}"),
    };
    assert_eq!(to(push()), ("GitHub".into(), "me/bookshop".into()));
    s.git(&["remote", "set-url", "--add", "--push", "origin", "https://example.org/you/other.git"]);
    assert_eq!(to(push()), ("example.org".into(), "you/other".into()), "받아 오는 곳이 아니라 올라가는 곳");
    s.git(&["remote", "set-url", "--add", "--push", "origin", "https://github.com/me/bookshop.git"]);
    assert_eq!(push(), None, "두 군데로 간다");
    s.git(&["config", "--unset-all", "remote.origin.pushurl"]);
    for (key, val) in [("push.default", "upstream"), ("push.followTags", "true"), ("remote.origin.push", "refs/heads/main:refs/heads/live")] {
        s.git(&["config", key, val]);
        assert_eq!(push(), None, "{key}");
        let (lines, _) = card(&of(vec![], vec![s.at(1, "git push origin main")]), &[]);
        assert!(lines[0].detail.contains("github.com/me/bookshop"), "못 풀어도 올라가는 곳은 보인다: {}", lines[0].detail);
        s.git(&["config", "--unset", key]);
    }
    assert!(push().is_some());
    let far = Item { cwd: "/".into(), ..s.bash(1, &format!("git -C {} push origin main; true", s.dir.display()), "") };
    assert!(card(&of(vec![], vec![far]), &[]).0[0].detail.contains("github.com/me/bookshop"));
}

#[cfg(unix)]
#[test]
fn an_act_is_the_same_only_while_what_it_opens_is_the_same() {
    let s = shop();
    s.write("r.py", "open('d.json')");
    s.write("d.json", "{}");
    s.write("pk/__init__.py", "");
    for (cmd, file) in [
        ("python3 -m pk.go", "pk/go.py"),
        ("python3 r.py", "d.json"),
        ("curl -T u.txt https://x.example", "u.txt"),
        ("curl -T 'a b.txt' https://x.example", "a b.txt"),
        ("curl '-Fx=@a b.txt;type=t/p' https://x.example", "a b.txt"),
        ("curl -T *.txt https://x.example", "zz.txt"),
    ] {
        s.write(file, "x");
        let before = s.mark(cmd);
        assert_eq!(before, s.mark(cmd), "{cmd}");
        s.write(file, "x#2");
        assert_ne!(before, s.mark(cmd), "{cmd}");
    }
    let mark = |input: Value| Act::new("Bash", &input, "/").mark();
    assert_eq!(mark(json!({"command": "ls", "description": "보기"})), mark(json!({"timeout": 5, "command": "ls"})), "설명은 하는 일이 아니다");
    assert_ne!(mark(json!({"command": "ls"})), mark(json!({"command": "ls "})));
}

#[cfg(unix)]
#[test]
fn what_is_deleted_by_its_full_path_is_told_shortly() {
    let s = shop();
    s.write("old/a.log", "a");
    let line = |cmd: String| card(&of(vec![], vec![s.at(1, &cmd)]), &[]).1.line;
    let inside = line(format!("rm -r {}/old", s.dir.display()));
    assert!(inside.contains("폴더에서 old") && !inside.contains(&*s.dir.to_string_lossy()), "{inside}");
    let far = line(format!("rm -r {}/옛것", conf::home().display()));
    assert!(far.starts_with("~/옛것을 지워요.") && !far.contains("폴더에서"), "{far}");
}

#[cfg(unix)]
#[test]
fn a_command_that_names_full_paths_is_the_same_from_any_folder() {
    let same = |cmd: &str| Act::new("Bash", &json!({"command": cmd}), "/").anywhere();
    assert!(["rm -r /a/b", "rm -rf '/a/b c' ~/d", "mv /a/b /c/"].iter().all(|c| same(c)));
    let open = ["rm -r b", "rm", "rm -r /a/b ../c", "rm /a && rm b", "rm /a; ls", "rm $D/a", "rm /a\nrm b", "npm run ship", "python3 /a/b.py"];
    assert_eq!(open.iter().filter(|c| same(c)).count(), 0);
}

#[test]
fn a_push_is_the_same_only_while_the_same_commits_go_out() {
    let s = shop();
    s.git(&["commit", "-q", "--allow-empty", "-m", "하나"]);
    s.git(&["branch", "side"]);
    let forms = ["git push origin side:x", "git push --all origin", "git push origin 'side*'", "git push --tags --quiet origin side", "git push"];
    let (before, other) = (forms.map(|f| s.heads(f)), s.heads("git push origin main"));
    s.git(&["commit", "-q", "--allow-empty", "-m", "둘"]);
    s.git(&["branch", "-f", "side"]);
    s.git(&["reset", "-q", "--hard", "HEAD~1"]);
    for (form, old) in forms.iter().zip(&before) {
        assert_ne!(*old, s.heads(form), "{form}: 나갈 가지가 움직였다");
    }
    assert_eq!(other, s.heads("git push origin main"), "상관없는 가지가 움직인 것은 같은 동작이다");
    assert_eq!(s.heads("ls"), json!({}));
    // plop 이 연 가지는 원본에 다 들어간 뒤에는 어디에 있어도 같다. 다른 가지는 움직이면 다르다
    for (branch, same) in [("side", true), ("theirs", false)] {
        s.git(&["branch", "-f", branch, "HEAD"]);
        s.git(&["commit", "-q", "--allow-empty", "-m", "셋"]);
        let before = s.heads("sh a.sh && git push origin main");
        s.git(&["branch", "-f", branch, "HEAD"]);
        assert_eq!(before == s.heads("sh a.sh && git push origin main"), same, "{branch}");
    }
}

#[cfg(unix)]
#[test]
fn a_leave_holds_once_and_only_for_the_very_same_act() {
    let (s, room) = (crate::store::memory_store(), shop());
    let id = s.add_job(crate::store::NewJob { title: "보내기".into(), ..Default::default() });
    let j = s.job(id).unwrap();
    room.write("prep.sh", "true\n");
    room.git(&["add", "-A"]);
    room.git(&["commit", "-qm", "하나"]);
    let x = room.at(1, "sh prep.sh && git push origin main:y");
    let cmd = st(&x.input["command"]).to_string();
    let grant = || defer::grant(&s, id, &[Item { fp: Act::new("Bash", &x.input, &x.cwd).mark(), ..x.clone() }]);
    let passes = |input: Value| take(&s, &j, "Bash", &input, &x.cwd);
    assert!(!passes(x.input.clone()), "허락이 없다");
    grant();
    room.write("prep.sh", "echo 바뀜\n");
    assert!(!passes(x.input.clone()), "부르는 스크립트가 바뀌었다");
    room.write("prep.sh", "true\n");
    assert!(!passes(json!({"command": format!("{cmd}y")})), "명령이 다르다");
    room.git(&["commit", "-q", "--allow-empty", "-m", "더"]);
    assert!(!passes(x.input.clone()), "나갈 커밋이 늘었다");
    grant();
    assert!(passes(json!({"command": cmd, "description": "다른 설명"})));
    assert!(!passes(x.input.clone()), "한 번만 통한다");
    grant();
    let mut old = s.get(&ok_key(id));
    old.as_object_mut().unwrap().values_mut().for_each(|l| l["until"] = json!(now() - 1.0));
    s.set(&ok_key(id), old);
    assert!(!passes(x.input.clone()), "하루가 지났다");
}

#[test]
fn only_what_a_button_can_say_becomes_its_name() {
    assert_eq!((does("올리기"), does("지우기"), does("닫기")), (Some("올려요"), Some("지워요"), None));
    assert!(granted(" [마지막 확인] 하나") && !granted("하나 [마지막 확인]"));
}

#[test]
fn every_word_around_the_card_is_said_in_english_too() {
    let said = [
        KIND,
        NOTE,
        "아직 실행하지 않은 작업이에요.",
        "작업을 마치고 마지막 확인을 요청했어요.",
        "마지막에 확인할게요: Paper",
        "추천대로 골랐어요: Paper → Ivory",
        "직접 해 주셔야 해요: Pay",
        "이렇게 정했어요",
        "직접 해 주셔야 하는 일",
        BY_HAND,
        "고칠 곳 말하기",
        "고칠 곳을 적어 주세요.",
        "이어서 고치고 있어요",
        "이어서 말씀하신 것을 먼저 해요",
        "이 일을 지금 하고 있어요. 끝난 뒤에 다시 말해 주세요.",
        "이 일을 지금 하고 있어요. 끝난 뒤에 다시 눌러 주세요.",
        "이미 답한 확인이에요.",
        "카드를 열어 내용을 확인한 뒤 눌러 주세요.",
        "카드에 없는 항목이에요. 카드를 다시 열어 주세요.",
        "합치기만 하기",
        "합칠 변경 내용이 없어요. 카드를 다시 열어 주세요.",
        "이 화면에서는 내용을 다 볼 수 없어요. 웹의 plop 에서 카드를 펼쳐 보고 눌러 주세요.",
        "내용이 바뀌어서 카드를 새로 보냈어요",
        "그사이 내용이 바뀌어서 카드를 새로 보냈어요. 다시 확인해 주세요.",
        "적용할 항목을 하나 이상 남겨 주세요.",
        "올리기 · 2개 제외",
        "시작했어요",
        "적용했어요",
        "내용이 바뀌어서 다시 확인할게요",
        "충돌을 해결하고 있어요",
        "Books: 카드를 낸 뒤에 내용이 바뀌어서 합치지 않았어요. 바뀐 내용으로 다시 확인할게요.",
        "원본에 합치지 못했어요: no room",
        "버렸어요. 원본은 그대로예요",
        "버렸어요. 원본은 그대로이고, 나머지 작업도 하지 않았어요.",
        "중단한 작업의 변경 내용도 포함돼 있어요",
        "검토를 통과하지 못했어요: x",
        "올릴 명령 적기",
        "마지막 확인에서 이번만 허용",
        "지금은 하지 않음",
        "마지막 확인을 기다려요",
        "아래 카드에서 허용하면 합쳐요.",
        "마지막 확인에서 제외했어요.",
        "변경 내용을 저장했어요. 마지막 확인에서 허용하면 원본에 합쳐요.",
        "일을 지워서 내렸어요",
        "추천대로 정했어요",
        "plop이 명령 내용을 모두 확인하지 못해서, 실행해도 되는지 물어요.",
        "허용한 올리기는 이미 실행했어요: Books",
        "마지막에 한 번만 확인",
        "Books 변경 내용을 원본에 합치고 예약을 만들까요?",
        "Books 변경 내용을 원본에 합치고 코드를 실행할까요?",
        "프로젝트 2개의 변경 내용을 원본에 합치고 파일 2개를 지울까요?",
        "파일 2개 지우기 등 5가지 작업을 진행할까요?",
        "Books 변경 내용 합치기 등 3가지 작업을 진행할까요?",
        "변경 내용 올리기 등 3가지 작업을 진행할까요?",
        "예약 만들기",
        "예약 만들기 2개",
        "예약을 만들까요?",
        "예약 2개를 만들까요?",
        "'Read' 예약을 만들어요. 9:00, 이 스레드에서 이어서 해요.",
        "예약을 만들었어요",
        "예약을 만들지 못했어요: x",
        "github.com 에 로그인하기",
        "GitHub. 로그인한 뒤 이 대화에 이어서 해 달라고 말해 주세요.",
        "로그인한 뒤 이 대화에 이어서 해 달라고 말해 주세요.",
        pc!("묻지 않고 끝까지 진행해요. 원본 삭제, 인증 정보 접근, 결제, 다른 사람에게 보내는 메일과 메시지, 중요한 외부 전송, 운영 서버와 보안 설정 변경은 마지막에 한 번에 확인해요. PC 접근은 직접 켜 주세요."),
    ];
    assert_eq!(without_english(said), Vec::<String>::new());
    let soon =
        ["지우기", "보내기", "올리기", "실행하기", "합치기", "넣기", "진행하기", "보기", "예약 만들기"].map(|k| format!("3초 뒤에 {}", does(k).unwrap()));
    assert_eq!(without_english(soon), Vec::<String>::new());
}

#[test]
fn an_empty_record_leaves_nothing_behind() {
    let s = crate::store::memory_store();
    Rec { seq: 3, ..Rec::default() }.save(&s, 7);
    assert_eq!(Rec::load(&s, 7).seq, 3);
    Rec::default().save(&s, 7);
    assert!(s.get("lastask:7").is_null() && !has(&s, 7));
}

#[cfg(unix)]
#[test]
fn apple_review_one_yes_is_for_only_one_command_once() {
    let (s, room) = (crate::store::memory_store(), shop());
    let id = s.add_job(crate::store::NewJob { title: "이번 판 올리기".into(), ..Default::default() });
    let j = s.job(id).unwrap();
    let x = room.at(1, "bash newapp.sh testflight .");
    let item = Item { fp: Act::new("Bash", &x.input, &x.cwd).mark(), ..x.clone() };
    let passes = |input: &Value| take(&s, &j, "Bash", input, &x.cwd);
    assert!(!passes(&x.input));
    defer::grant(&s, id, &[item]);
    assert!(!passes(&room.at(2, "fastlane deliver").input));
    assert!(passes(&x.input));
    assert!(!passes(&x.input));
}
