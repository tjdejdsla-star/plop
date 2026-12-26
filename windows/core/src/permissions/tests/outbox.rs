//! 메일과 메신저 앱을 시켜 보내는 길들. 빠져나가는 길을 찾으면 여기에 한 줄 더한다.
use super::super::outbox::{Look, Touched};
use super::super::shell::Shell;
use super::*;

struct Bench {
    g: Ground,
    dir: std::path::PathBuf,
    touched: Touched,
}

impl Bench {
    fn new() -> Bench {
        let dir = crate::temp::folder("outbox");
        let put = |name: &str, body: &str| std::fs::write(dir.join(name), body).unwrap();
        put("a.applescript", "tell application \"Mail\"\nset m to make new outgoing message\nsend m\nend tell");
        put("a.js", "Application('Mail').outgoingMessages[0].send()");
        put("ok.applescript", "tell application \"Finder\" to activate");
        put("run.sh", "#!/bin/sh\nosascript a.applescript\n");
        put("up.sh", "#!/bin/sh\nif true; then bash run.sh; fi\n");
        put("m.py", "import smtplib\nsmtplib.SMTP('x').sendmail(a, b, c)");
        put("note.py", "print('메일 앱 Mail 과 send')");
        put("press.py", "import subprocess\nsubprocess.run(['osascript', '-e', 'tell application \"System Events\" to keystroke \"d\"'])");
        std::fs::write(dir.join("b.scpt"), b"FasdUAS 1.101.10\0\0\0").unwrap();
        std::fs::create_dir_all(dir.join("deep")).unwrap();
        std::fs::write(dir.join("deep/r2.sh"), "osascript -e 'tell app \"Mail\" to send m'").unwrap();
        Bench { g: unix(), dir, touched: Touched::default() }
    }
    fn at(&self, cmd: &str, job: Option<i64>, front: &str) -> bool {
        let cwd = self.g.make(self.dir.display().to_string());
        Look { g: &self.g, cwd: &cwd, job, touched: &self.touched, front: &|| front.into() }.read(Shell::Bash, cmd) != crate::permissions::outbox::Seen::Nothing
    }
    fn sends(&self, cmd: &str) -> bool {
        self.at(cmd, None, "com.apple.finder")
    }
}

#[test]
fn telling_an_app_to_send_is_always_seen() {
    let b = Bench::new();
    let rows = [
        r#"osascript -e 'tell application "Mail" to send theMessage'"#,
        r#"osascript -e 'tell app "Mail"' -e 'send m' -e 'end tell'"#,
        r#"osascript -e 'tell application id "com.apple.mail" to send m'"#,
        r#"osascript -l JavaScript -e 'Application("Mail").outgoingMessages[0].send()'"#,
        r#"osascript -l JavaScript -e "const M = Application('Messages'); M.send('hi', {to: b})""#,
        r#"osascript -e 'set n to "Mail"' -e 'tell application n to send m'"#,
        r#"osascript -e 'on run argv' -e 'tell application (item 1 of argv) to send m' -e 'end run' Mail"#,
        r#"osascript -e 'tell application "System Events" to tell process "Mail" to click button 1 of window 1'"#,
        r#"osascript -l JavaScript -e 'Application("System Events").processes["Mail"].windows[0].buttons[0].click()'"#,
        r#"osascript -l JavaScript -e 'Application("System Events").applicationProcesses.byName("KakaoTalk").windows[0].buttons[0].click()'"#,
        r#"osascript -l JavaScript -e 'Application("System Events").processes.whose({name: "Mail"})[0].windows[0].buttons[0].click()'"#,
        r#"osascript -l JavaScript -e 'const n = "Mail"; Application("System Events").processes.byName(n).windows[0].buttons[0].click()'"#,
        r#"python3 -c "from Foundation import NSAppleScript; NSAppleScript.alloc().initWithSource_('tell application \"Mail\" to send m')""#,
        "agent-desktop click @e3 --app Mail",
        "agent-desktop press cmd+v --app 카카오톡",
        "A=KakaoTalk; agent-desktop click @e3 --app \"KakaoTalk\"",
        "open -a Mail && cliclick c:200,300",
        "shortcuts run '메일 보내기'",
        "open 'shortcuts://run-shortcut?name=a'",
        "automator send.workflow",
        "curl --url smtps://smtp.example.com --mail-rcpt a@b.c",
        "cat > x.applescript <<'E'\ntell application \"Mail\" to send m\nE\nosascript x.applescript",
    ];
    let bad: Vec<_> = rows.iter().filter(|c| !b.sends(c)).collect();
    assert!(bad.is_empty(), "{bad:#?}");
}

#[test]
fn a_script_is_opened_before_it_runs() {
    let b = Bench::new();
    let rows = [
        "osascript a.applescript",
        "/usr/bin/osascript -l JavaScript a.js",
        "osascript < a.applescript",
        "cat a.applescript | osascript",
        "osascript b.scpt",
        "osascript nope.applescript",
        "osascript \"$F\"",
        "bash run.sh",
        "./run.sh",
        "sh ./run.sh now",
        "bash up.sh",
        "cat run.sh | bash",
        "bash < run.sh",
        "echo a > b; bash run.sh",
        "ls | xargs bash run.sh",
        "python3 m.py",
        "cat m.py | python3 -",
        "cd deep && bash r2.sh",
    ];
    let bad: Vec<_> = rows.iter().filter(|c| !b.sends(c)).collect();
    assert!(bad.is_empty(), "{bad:#?}");
}

/// 옵션을 앞에 둔 스크립트, 먼저 읽게 한 파일, 흘려 넣은 글도 속까지 본다.
#[test]
fn a_script_after_options_or_loaded_first_is_read_too() {
    let b = Bench::new();
    for (name, body) in [
        ("opt.sh", "#!/bin/sh\nosascript -e 'tell application \"Mail\" to send m'\n"),
        ("fine.sh", "#!/bin/sh\necho hi\n"),
        ("opt.js", "require('child_process').execSync(`osascript -e 'tell application \"Mail\" to send m'`)\n"),
        ("fine.js", "console.log(1)\n"),
    ] {
        std::fs::write(b.dir.join(name), body).unwrap();
    }
    let rows = [
        "bash -e X.sh",
        "bash +e X.sh",
        "bash -m X.sh",
        "sh - X.sh",
        "env A=1 bash -e X.sh",
        "timeout 5 bash -e X.sh",
        "cat X.sh | bash -e",
        "cat X.sh | bash -s",
        "node -r ./fine.js X.js",
        "node -r ./X.js fine.js",
        "node --require=./X.js fine.js",
        "node -r ./X fine.js",
        "node --import file://HERE/X.js fine.js",
        "ts-node -r ./fine.js X.js",
        "deno run --preload ./X.js fine.js",
        "deno run --env-file X.js 3",
    ];
    let with = |c: &str, name: &str| c.replace('X', name).replace("HERE", &b.dir.to_string_lossy());
    let missed: Vec<_> = rows.iter().filter(|c| !b.sends(&with(c, "opt"))).collect();
    let asked: Vec<_> = rows.iter().filter(|c| b.sends(&with(c, "fine"))).collect();
    assert!(missed.is_empty() && asked.is_empty(), "못 본 것 {missed:#?}\n괜히 물은 것 {asked:#?}");
    assert!(b.sends("cat > mk.js <<'E'\nrequire('child_process').execSync('osascript a.applescript')\nE\nnode -r ./mk fine.js"));
    assert!(b.sends("node --import \"data:text/javascript,import('child_process').then(c => c.execSync('osascript a.applescript'))\" fine.js"));
    let plain =
        ["node --import node:fs fine.js", "bash -e -c 'echo hi'", "node -e 'console.log(1)'", "perl -e 'print 1'", "ruby -e 'puts 1'", "echo hi | bash -"];
    assert_eq!(plain.iter().filter(|c| b.sends(c)).collect::<Vec<_>>(), Vec::<&&str>::new());
}

#[test]
fn reading_mail_and_talking_about_it_is_not_sending() {
    let b = Bench::new();
    let rows = [
        "ls -la",
        "grep -rIl -i \"gmail_send\\|smtp\\|sendmail\" . | head",
        "grep -rn 'tell application \"Mail\" to send' .",
        "git commit -m 'Mail 앱 메시지 보내기, smtplib 빼기'",
        "cat a.applescript",
        "wc -l run.sh m.py",
        "osascript ok.applescript",
        "python3 note.py",
        "cat note.py | python3 -",
        "python3 - run.sh <<'P'\nprint(1)\nP",
        "cat > f.applescript <<'E'\ntell application \"Finder\" to activate\nE\nosascript f.applescript",
        "shortcuts list",
        r#"osascript -e 'tell application "Mail" to get subject of messages of inbox'"#,
        r#"osascript -e 'tell application "Finder" to get name of front window'"#,
        "agent-desktop snapshot --app Mail",
        "agent-desktop click @e3 --app TextEdit",
        "open -a Mail",
        "curl https://example.invalid/mail",
    ];
    let bad: Vec<_> = rows.iter().filter(|c| b.sends(c)).collect();
    assert!(bad.is_empty(), "{bad:#?}");
}

#[test]
fn a_press_with_no_app_named_goes_to_the_app_in_front() {
    let b = Bench::new();
    let press = r#"osascript -e 'tell application "System Events" to keystroke "d" using {command down, shift down}'"#;
    assert!(!b.at(press, Some(1), "com.apple.finder"));
    assert!(b.at(press, Some(1), "com.apple.mail"));
    assert!(b.at(press, Some(1), "?"));
    assert!(b.at("python3 press.py", Some(1), "com.kakao.KakaoTalkMac"));
    // 메일을 본 일은 다른 앱을 볼 때까지 거기에 누르는 것으로 본다
    assert!(!b.at("agent-desktop snapshot --app Mail", Some(2), ""));
    assert!(b.at("agent-desktop click @e9", Some(2), ""));
    assert!(!b.at("agent-desktop click @e9", Some(3), ""));
    assert!(!b.at("agent-desktop snapshot --app TextEdit", Some(2), ""));
    assert!(!b.at("agent-desktop click @e9", Some(2), ""));
}

/// 가는 길을 한 겹 더 둔 것들: 감싸는 프로그램, 함수, 배열, 방금 적은 스크립트, 별표, 코드가 부르는 것.
#[test]
fn a_script_behind_another_is_opened_too() {
    let b = Bench::new();
    let put = |name: &str, body: &str| {
        let at = b.dir.join(name);
        std::fs::create_dir_all(at.parent().unwrap()).unwrap();
        std::fs::write(at, body).unwrap();
    };
    put("ok.py", "print(1)\n");
    put("ok.sh", "#!/bin/bash\nls\n");
    put("tests/a_test.py", "print('a')\n");
    put("tests/b_test.py", "print('b')\n");
    put("bad/a_test.py", "print('a')\n");
    put("bad/z_test.py", "import smtplib\n");
    put("arg.sh", "#!/bin/bash\npython3 \"$1\"\n");
    put("pass.sh", "#!/bin/bash\n\"$@\"\n");
    put("one.sh", "#!/bin/bash\nn=$1; shift\n\"$@\" > /tmp/$n.log\n");
    let bad: Vec<_> = BEHIND.iter().filter(|c| !b.sends(c)).collect();
    assert!(bad.is_empty(), "놓침: {bad:#?}");
    let bad: Vec<_> = PLAIN.iter().filter(|c| b.sends(c)).collect();
    assert!(bad.is_empty(), "괜히 물음: {bad:#?}");
}

const BEHIND: &[&str] = &[
    "perl -e 'alarm 5; exec @ARGV' python3 m.py",
    "perl -e 'alarm shift; exec @ARGV' 60 bash run.sh",
    "ruby -e 'exec(*ARGV)' bash run.sh",
    "python3 -c 'import os,sys; os.execvp(sys.argv[1], sys.argv[1:])' bash run.sh",
    "timeout -k 5 60 python3 m.py",
    "nice -n 10 bash run.sh",
    "caffeinate -i bash run.sh",
    "stdbuf -oL bash run.sh",
    "arch -arm64 bash run.sh",
    "ls | xargs -I{} -P 4 python3 m.py {}",
    "env -u X bash run.sh",
    "uv run --no-project python m.py",
    "uv run m.py",
    "run(){ \"$@\"; }; run python3 m.py",
    "run(){ n=$1; shift; \"$@\" > /tmp/$n.log 2>&1; }\nrun a python3 ok.py\nrun b bash run.sh",
    "t(){ python3 $1.py; }; t m",
    "function t { bash \"$1\"; }; t run.sh",
    "f(){ g \"$@\"; }; g(){ bash $1; }; f run.sh",
    "f(){ $1; }; f ./run.sh",
    "c=(bash run.sh); \"${c[@]}\"",
    "c=(python3); c+=(m.py); \"${c[@]}\"",
    "a=($(bash run.sh))",
    "a=(1 2)\nbash run.sh",
    "cat > r.sh <<'E'\n\"$@\"\nE\nbash r.sh python3 m.py",
    "cat > r.sh <<'E'\npython3 $1\nE\nzsh r.sh m.py",
    "cat > r.sh <<'E'\ncd ${0:h}; bash run.sh\nE\nzsh r.sh",
    "bash pass.sh python3 m.py",
    "bash one.sh a ./run.sh",
    "bash arg.sh m.py",
    "# don't\nbash run.sh",
    "echo a # it's\nbash run.sh # x",
    "for t in bad/*_test.py; do python3 $t; done",
    "for f in run ok; do bash $f.sh; done",
    "X=ok.py; X=m.py; python3 $X",
    "set -- m.py x; python3 $1",
    "bash <(cat run.sh)",
    "python3 - <<'E'\nimport subprocess\nsubprocess.run(['bash', 'run.sh'])\nE",
    "node -e 'require(\"child_process\").execSync(\"bash run.sh\")'",
    "cat > a.mjs <<'E'\nimport {spawnSync} from 'node:child_process'\nspawnSync('bash', ['run.sh'], {})\nE\nnode a.mjs",
    "git commit -q -F - <<'M' && bash run.sh\nit's\nM",
    "for ((i=0;i<3;i++)); do bash run.sh; done",
    "(( $a < 3 )) && bash run.sh",
];

const PLAIN: &[&str] = &[
    "perl -e 'alarm 5; exec @ARGV' python3 ok.py",
    "ls | xargs -n 1 bash ok.sh",
    "run(){ n=$1; shift; \"$@\" > /tmp/$n.log 2>&1; }\nrun a python3 ok.py\nrun b bash ok.sh",
    "t(){ python3 tests/$1_test.py; }; t a; t b",
    "for t in tests/*_test.py; do python3 $t; done",
    "for t in $(ls tests/*_test.py | grep -v zz | head -5); do python3 $t; done",
    "bash arg.sh ok.py",
    "for f in ok.py tests/a_test.py; do bash arg.sh $f; done",
    "bash ok.sh \"$X\" $(date +%s)",
    "for d in tests bad; do (cd \"$d\" && python3 a_test.py); done",
    "set -- ok.py x; python3 $1",
    "cat > r.sh <<'E'\npython3 \"$1\"\nE\n",
    "t(){ python3 \"$1\"; }; echo",
    "echo a # it's fine",
    "gh pr create --title a --body-file - <<'E'\nIt's $5 and `code`\nE",
    "git commit -q -F - <<'M' || echo no\n메일을 send 하는 osascript 는 묻는다. Mail\nM",
    "python3 - <<'E'\nimport subprocess\nx=subprocess.run(['git','--version'],capture_output=True).stdout\nprint('$x', x)\nE",
];
