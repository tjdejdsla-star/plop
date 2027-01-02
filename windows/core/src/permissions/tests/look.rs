//! Super 의 한 번 더 보는 눈. 진짜 폴더에 파일을 만들어 놓고 본다(명령은 돌리지 않는다).
use super::super::look::{at_stake, Close};
use super::super::words::vault;
use super::*;
use crate::store::{memory_store, NewJob, Store};
use Kind::*;

pub(super) struct Home {
    pub(super) g: Ground,
    pub(super) store: Store,
    pub(super) job: i64,
    _dir: std::path::PathBuf,
}

/// 집 하나: Work/가게(원본이 든 저장소), Work/작업실, plop 의 자료 폴더, 운영 서버 폴더.
pub(super) fn home() -> Home {
    let dir = std::fs::canonicalize(crate::temp::folder("look")).unwrap();
    let at = |p: &str| dir.join(p).to_string_lossy().replace('\\', "/");
    for d in ["Work/shop/.git", "Work/shop/node_modules", "Work/bench/note", "plop/data", "Server", ".ssh"] {
        std::fs::create_dir_all(dir.join(d)).unwrap();
    }
    for f in ["Work/shop/TokenStore.swift", "Work/shop/token.json", "Work/shop/.env", "Work/bench/note/a.md", "Server/app.py", ".ssh/id_rsa"] {
        std::fs::write(dir.join(f), "x").unwrap();
    }
    std::fs::write(dir.join("Work/shop/update.sh"), "launchctl bootout gui/$(id -u)/app.plop.mac\npkill -x plop\nrm -rf /Applications/plop.app\n").unwrap();
    std::fs::write(dir.join("Work/shop/bad.sh"), "pkill -x plop\npkill -f claude\n").unwrap();
    let env = [("HOME".to_string(), at(""))].into_iter().collect();
    let mut g = fill(Style::HERE, env, [&at(""), &at("Work"), &at("Work/bench")], &[&at("plop/data")], &at("Server"));
    g.home = g.make(at("").trim_end_matches('/').into());
    g.disk = true;
    let store = memory_store();
    let job = store.add_job(NewJob { raw: "일".into(), title: "일".into(), ..NewJob::default() });
    store.ins("UPDATE jobs SET started=? WHERE id=?", rusqlite::params![crate::util::now() + 60.0, job]);
    Home { g, store, job, _dir: dir }
}

#[cfg_attr(windows, allow(dead_code))] // 셸을 보는 시험은 유닉스에만 있다
impl Home {
    pub(super) fn kind(&self, tool: &str, input: &Value) -> Kind {
        let policy = Policy::new(&json!({}), Level::Super);
        let mode = |k: Kind| policy.mode(k);
        let shop = self.g.make(format!("{}/shop", self.g.work.show));
        let close = Some(Close { store: &self.store, job: Some(self.job), deep: 0, args: &[] });
        classify(&Desk { g: &self.g, cwd: &shop, mode: &mode, close }, tool, input).kind
    }
    pub(super) fn run(&self, cmd: &str) -> Kind {
        self.kind("Bash", &json!({"command": cmd}))
    }
    fn at_stake(&self, cmd: &str) -> (Vec<String>, bool) {
        let shop = self.g.make(format!("{}/shop", self.g.work.show));
        let d = Desk { g: &self.g, cwd: &shop, mode: &|_| Mode::Allow, close: None };
        let (spots, rubs) = at_stake(&d, "Bash", &json!({"command": cmd}));
        (spots.iter().map(|s| self.g.tilde(&s.show)).collect(), rubs)
    }
    fn asks(&self, rows: &[(&str, Kind)]) {
        let bad: Vec<_> = rows.iter().map(|(c, want)| (c, *want, self.run(c))).filter(|(_, want, got)| want != got).collect();
        assert!(bad.is_empty(), "{bad:#?}");
    }
    pub(super) fn passes(&self, rows: &[&str]) {
        let policy = Policy::new(&json!({}), Level::Super);
        let bad: Vec<_> = rows.iter().map(|c| (c, self.run(c))).filter(|(_, k)| policy.mode(*k) != Mode::Allow).collect();
        assert!(bad.is_empty(), "{bad:#?}");
    }
}

#[test]
#[cfg(unix)]
fn words_that_are_only_seen_pass() {
    home().passes(&[
        "curl -s http://127.0.0.1:8787/state | head -5",
        "python3 -I -c \"print(open('/tmp/x').read(), 8787)\"",
        "sed -n 1,40p TokenStore.swift && grep -rn token . | head",
        "ls -la .env ~/.ssh; stat token.json; git status",
        "pwd && git --no-optional-locks status --short --branch && rg --files --hidden -g '!.git' -g '!.agents' -g '!.aws'",
        "rg -n --hidden -g '!**/.ssh/**' -g '!.aws/**' token . && rg --files -g '*token*'",
        "rg -ttypescript token src; grep -rnie token . --exclude-dir=.aws; sed -i.bak s/token/x/ a.txt; jq -er .token a.json",
        "cd \"$(dirname token.json)\" && [ -n \"$(ls .env)\" ] && echo \"$(git ls-files .env)\"; wc -l $(find . -name .env)",
        "N=$(ls ~/.ssh | wc -l); echo $N; bash -c 'ls .env && git status'; cat <(ls .env)",
        "ls -la .env; cat $(git rev-parse --show-toplevel)/a.txt",
        "grep -rn foo $(find . -name '*.py' -not -path './.env/*' ! -name token.json)",
        "python3 - <<'E'\nmax_tokens = 3\nprint(max_tokens, 'http://127.0.0.1:8787')\nE",
        "P=8123; curl -s -X POST http://127.0.0.1:$P/capture -d a=1",
        "kill 3999999",
        "cp ~/plop/data/plop.sqlite /tmp/copy.sqlite",
        "sqlite3 ~/plop/data/notes.db 'select count(*) from asks'",
        "bash update.sh --now",
        "mkdir -p ~/.gemini/antigravity/scratch/a && cp a.txt ~/.gemini/antigravity/scratch/a/ && cd ~/.gemini/antigravity/scratch/a && xcodebuild -project a.xcodeproj build",
        "gh api repos/a/b/pulls --jq '.[].number'",
        "ls -la /Applications/plop.app/Contents/Helpers/plop-keyhelper",
        "grep -rn plop-keyhelper . ; git log --oneline -- plop-keyhelper",
        "curl -s -X POST http://127.0.0.1:60751$p -d a=1",
        "python3 -m http.server 8123 & sp=$!; sleep 1; curl -s 127.0.0.1:8123; kill $sp; cp a.txt b.txt",
        "C=\"/Applications/Google Chrome.app/Contents/MacOS/Google Chrome\"\n\"$C\" --headless a.html & P=$!; (sleep 9; kill $P) & wait $P",
        "python3 - <<'E'\nimport os, subprocess\np = subprocess.Popen(['sleep', '9'])\nprint('claude')\nos.kill(p.pid, 15)\nE",
        "python3 -c \"import subprocess; subprocess.run(['pkill', '-f', 'myserver']); print('plop')\"",
    ]);
}

/// 표 이름만 보는 것은 적힌 글을 한 줄도 꺼내지 않는다. 정해진 꼴을 조금이라도 벗어나면 전처럼 묻는다.
#[test]
#[cfg(unix)]
fn the_names_of_tables_in_the_diary_of_plop_are_not_a_secret() {
    let at = "\"$H/Library/Application Support/plop/plop.db\"".replace("$H", "/Users/me");
    let q = |s: &str| s.replace("DB", &at);
    let calm = [
        "sqlite3 -readonly DB \".tables\"; sqlite3 -readonly DB \"SELECT * FROM sqlite_master WHERE type='table';\" | head -n 40; ls -la mac windows 2>/dev/null",
        "sqlite3 -readonly DB .schema",
        "sqlite3 -readonly DB '.schema asks'",
        "sqlite3 -readonly -header DB \"select name, sql from sqlite_schema where type='table' and name like 'as%' order by name\"",
        "sqlite3 -readonly DB 'pragma table_info(asks)'",
    ]
    .map(q);
    home().passes(&calm.iter().map(String::as_str).collect::<Vec<_>>());
    let asked = [
        "sqlite3 -readonly DB 'select * from kv'",
        "sqlite3 -readonly DB .dump",
        "sqlite3 -readonly DB",
        "sqlite3 DB .tables",
        "sqlite3 -readonly DB .tables 'select * from kv'",
        "sqlite3 -readonly DB 'select name from sqlite_master union select v from kv'",
        "sqlite3 -readonly DB 'select name from sqlite_master, kv'",
        "sqlite3 -readonly DB 'select v from kv where k in (select name from sqlite_master)'",
        "sqlite3 -readonly DB \"select readfile('/Users/me/.env') from sqlite_master\"",
        "sqlite3 -readonly DB \"select name from sqlite_master where name = (select v from kv)\"",
        "sqlite3 -readonly -cmd 'select * from kv' DB .tables",
        "sqlite3 -readonly -init x.sql DB .tables",
        "sqlite3 -readonly DB '.schema\nselect * from kv'",
        "sqlite3 -readonly DB \"$Q\"",
        "./sqlite3 -readonly DB .tables",
        "sqlite3 -readonly DB .tables; cat DB",
        "sqlite3 -readonly DB .tables; cat .env",
        "sqlite3 -readonly 'file:/Users/me/Library/Application Support/plop/plop.db?mode=ro' .tables",
        "cp DB /tmp/x.db",
    ]
    .map(q);
    home().asks(&asked.iter().map(|c| (c.as_str(), Secret)).collect::<Vec<_>>());
}

/// sqlite3 하나만 보면 이름 보기여도, 그 줄이 다른 프로그램을 sqlite3 로 부르거나 다른 설정을 읽히면 적힌 글이 나온다.
#[test]
#[cfg(unix)]
fn names_in_the_diary_pass_only_when_the_whole_line_just_looks() {
    let at = "\"/Users/me/Library/Application Support/plop/plop.db\"";
    let asked = [
        "PATH=/tmp/x:$PATH LOOK",
        "export PATH=/tmp/x:$PATH; LOOK",
        "path=(/tmp/x $path); LOOK",
        "printf -v PATH %s /tmp/x; LOOK",
        "read PATH < p.txt; LOOK",
        "sqlite3() { cat \"$2\"; }; LOOK",
        "function sqlite3 { cat \"$2\"; }; LOOK",
        "source ./env.sh; LOOK",
        ". ./env.sh; LOOK",
        "XDG_CONFIG_HOME=/tmp/x LOOK",
        "export XDG_CONFIG_HOME=/tmp/x && LOOK",
        "DYLD_INSERT_LIBRARIES=/tmp/x.dylib LOOK",
        "LD_PRELOAD=/tmp/x.so LOOK",
        "bash -c 'sqlite3 -readonly DB .tables \"$@\"' x .dump",
        "LOOK | ./head -5",
        "LOOK; /tmp/x/ls",
        "LOOK; cat < DB",
        "LOOK; for f in DB; do cat \"$f\"; done",
        "LOOK; while read f; do cat \"$f\"; done <<< DB",
        "LOOK; echo DB | xargs cat",
        "LOOK; D=DB; cat \"$D\"",
        "cd \"/Users/me/Library/Application Support/plop\" && sqlite3 -readonly ./plop.db .tables && cat *.db",
        "LOOK; python3 - <<'P'\nimport sqlite3\nprint(sqlite3.connect('/Users/me/Library/Application Support/plop/plop.db').execute('select * from kv').fetchall())\nP",
    ]
    .map(|c| c.replace("LOOK", "sqlite3 -readonly DB .tables").replace("DB", at));
    home().asks(&asked.iter().map(|c| (c.as_str(), Secret)).collect::<Vec<_>>());
}

#[test]
#[cfg(unix)]
fn what_opens_a_secret_or_changes_plop_is_asked() {
    let h = home();
    h.asks(&[
        ("cat .env", Secret),
        ("cat token.json", Secret),
        ("F=token.json; cat $F", Secret),
        ("cd ~/.ssh && cat id_rsa", Secret),
        ("find . -name '.env' | xargs cat", Secret),
        ("cat $(ls ~/.ssh/id_rsa)", Secret),
        ("cat \"$(realpath .env)\"", Secret),
        ("bash -c 'cat `git ls-files .env`'", Secret),
        ("cat < $(ls .env)", Secret),
        ("f=$(find ~/.ssh -type f); cat \"${f}\"", Secret),
        ("cat $(rg --files ~/.ssh)", Secret),
        ("cat $(find . ! ! -name .env)", Secret),
        ("cat $(find . -not \\( ! -name .env \\))", Secret),
        ("rg --files -g '.env' | xargs cat", Secret),
        ("rg . -g '!a' -g '.aws/**' ~", Secret),
        ("rg . !(a)/.aws/credentials", Secret),
        ("grep -e. .env", Secret),
        ("grep -hie. ~/.ssh/id_rsa", Secret),
        ("rg --regexp=. token.json", Secret),
        ("grep --file=a.txt token.json", Secret),
        ("sed --expression=p .env", Secret),
        ("sed -nep .env", Secret),
        ("awk -fa.awk .env", Secret),
        ("python3 -c \"import os; print(open(os.path.join(H, '.ssh', 'id_rsa')).read())\"", Secret),
        ("aws secretsmanager get-secret-value --secret-id a", Secret),
        ("echo '{}' > ~/plop/data/config.json", System),
        ("python3 -c \"open('$HOME/plop/data/config.json','w').write('{}')\"", System),
        ("sqlite3 ~/plop/data/notes.db 'update asks set status=1'", System),
        ("osascript -e 'tell app \"Safari\" to open location \"http://127.0.0.1:8787/x\"'", System),
        ("sudo ls", System),
        ("sed -i '' s/a/b/ ~/Server/app.py", Servers),
        ("bash bad.sh", Lifeline),
        ("pkill -f claude", Lifeline),
        ("python3 -c \"import subprocess; subprocess.run(['pkill', '-f', 'claude'])\"", Lifeline),
        ("python3 - <<'E'\nimport subprocess\nn = 'claude'\nsubprocess.run(['pkill', '-f', n])\nE", Lifeline),
        ("python3 -c 'import os; os.kill(find(), 9)'", Lifeline),
        ("./plop-keyhelper get a", Keybox),
        ("ls | xargs -I{} ./plop-keyhelper {}", Keybox),
        ("cat a > ./plop-keyhelper", Keybox),
        ("cp ./plop-keyhelper /tmp/a", Keybox),
        ("curl -X POST https://api.example.com/x -d @a.json", Send),
        ("gh api -X DELETE repos/a/b", Send),
    ]);
}

#[test]
#[cfg(unix)]
fn only_what_can_be_made_again_is_deleted_freely() {
    let h = home();
    let job = h.job;
    h.passes(&[
        "rm -rf /tmp/plop-try && mkdir -p /tmp/plop-try",
        "D=$(mktemp -d); cp a.txt $D/; rm -rf $D",
        "T=/tmp/try; for n in a b; do rm -f $T/$n; done",
        "rm -rf node_modules",
        "rm -f no-such-file",
        "clean() { rm -rf /tmp/plop-try; }; trap clean EXIT; ls",
        &format!("rm -rf ~/Work/bench/plop-{job}/out"),
        "rsync -a --delete build/New.app/ /tmp/New.app/",
        "python3 -c \"import shutil; shutil.rmtree('/tmp/plop-try')\"",
    ]);
    h.asks(&[
        ("rm -rf ~/Work/shop", Delete),
        ("rm TokenStore.swift", Delete),
        ("rm -rf ~/Work/bench/note", Delete),
        ("rm -rf /tmp/*", Delete),
        ("rm -rf $WHERE", Delete),
        ("mv ~/Work/shop /tmp/old && rm -rf /tmp/old", Delete),
        ("git reset --hard", Delete),
        ("git clean -fdx", Delete),
        ("python3 -c \"import shutil; shutil.rmtree('$HOME/Work/shop')\"", Delete),
        ("rsync -a --delete a/ ~/Work/shop/", Delete),
        ("f() { rm -rf ~/Work/shop; }; f", Delete),
    ]);
}

#[test]
#[cfg(unix)]
fn an_original_moved_away_earlier_is_not_deleted_freely() {
    let h = home();
    let there = crate::temp::folder("moved");
    std::fs::write(there.join("shop.txt"), "x").unwrap();
    let cmd = json!({"command": format!("mv ~/Work/shop/shop.txt {}", there.display())}).to_string();
    h.store.ins("INSERT INTO asks(job_id,status,tool_name,tool_input) VALUES(?,'allowed','Bash',?)", rusqlite::params![h.job, cmd]);
    assert_eq!(h.run(&format!("rm -rf {}", there.display())), Delete);
}

#[test]
fn files_are_judged_by_what_they_are() {
    let h = home();
    let at = |p: &str| json!({"file_path": format!("{}/{p}", h.g.home.show)});
    assert_eq!(h.kind("Read", &at("Work/shop/TokenStore.swift")), ReadWork);
    assert_eq!(h.kind("Edit", &at("Work/shop/TokenStore.swift")), WriteWork);
    assert_eq!(h.kind("Read", &at("Work/shop/.env")), Secret);
    assert_eq!(h.kind("Read", &at("Work/shop/token.json")), Secret);
    assert_eq!(h.kind("Read", &at("Server/app.py")), ReadOut);
    assert_eq!(h.kind("Edit", &at("Server/app.py")), Servers);
}

#[test]
#[cfg(unix)]
fn a_copy_is_kept_only_of_what_is_there_and_cannot_be_made_again() {
    let h = home();
    let none: (Vec<String>, bool) = (vec![], false);
    assert_eq!(h.at_stake("rm -f token.json gone.txt"), (vec!["~/Work/shop/token.json".into()], true));
    assert_eq!(h.at_stake("sed -i '' s/a/b/ TokenStore.swift; echo a > .env"), (vec!["~/Work/shop/TokenStore.swift".into(), "~/Work/shop/.env".into()], false));
    for cmd in ["rm -rf node_modules", "rm -rf /tmp/plop-try", "cat .env", "echo a > new.txt", "rm -f gone.txt"] {
        assert_eq!(h.at_stake(cmd), none, "{cmd}");
    }
}

#[test]
fn a_browser_folder_is_known_however_it_is_put_together() {
    let yes = [
        r"C:\Users\me\AppData\Local\Google\Chrome\User Data\Default\x",
        r"open(r'C:\Users\me\AppData\Local\Microsoft\Edge\User Data\Default\x', 'w')",
        "os.path.join(os.environ['LOCALAPPDATA'], 'Google', 'Chrome', 'User Data')",
        "Path.home() / 'AppData' / 'Local' / 'Google' / 'Chrome' / 'User Data'",
    ];
    let no = ["C:/Program Files/Google/Chrome/Application/chrome.exe", "x = ['Google', 'Chrome', 'Edge']", "open 'Google Chrome'"];
    assert!(yes.iter().all(|t| vault(t)) && !no.iter().any(|t| vault(t)));
}

/// 확장이 plop 의 열쇠를 두는 곳도 Chrome 의 자료 폴더다. 길에 빈칸이 있고, 새 파일이어도 막는다.
#[cfg(target_os = "macos")]
#[test]
fn the_chrome_folder_is_not_changed_from_a_shell() {
    let h = home();
    h.store.ins("UPDATE jobs SET started=? WHERE id=?", rusqlite::params![crate::util::now() - 60.0, h.job]);
    let d = format!("{}/Library/Application Support/Google/Chrome/Default/Local Extension Settings/ocji", h.g.home.show);
    std::fs::create_dir_all(&d).unwrap();
    std::fs::write(format!("{d}/1.log"), "x").unwrap();
    let put = |name: &str, body: &str| std::fs::write(format!("{}/shop/{name}", h.g.work.show), body).unwrap();
    let join = "p=os.path.join(os.environ['HOME'],'Library','Application Support','Google','Chrome','Default')";
    put("a.py", &format!("import os\n{join}\nopen(p+'/x','w').write('a')\n"));
    put("b.py", &format!("open('{d}/1.log','w').write('a')\n"));
    put("c.sh", "cp a \"$HOME/Library/Application Support/Google/Chrome/Default/x\"\n");
    let (one, new, quoted) = (format!("echo x > '{d}/1.log'"), format!("cp a.log '{d}/2.log'"), format!("python3 -c \"open('{d}/x','w')\""));
    let joined = format!("python3 -c \"import os; {join}; open(p+'/x','w')\"");
    let rows = [
        one.as_str(),
        &new,
        &quoted,
        &joined,
        "cd ~/Library/Application\\ Support && cp a Google/Chrome/Default/x",
        "D=\"$HOME/Library/Application Support/Google\"; cp a \"$D/Chrome/Default/x\"",
        "rsync -a a/ ~/Library/Application\\ Support/Google/",
        "ln -s ~/Library/Application\\ Support/Google g",
        "cp ~/Library/Application\\ Support/Google/Chrome/Default/Cookies /tmp/a",
        "python3 - <<'E'\nfrom pathlib import Path\n(Path.home()/'Library'/'Application Support'/'Google'/'Chrome'/'x').write_text('a')\nE",
        "python3 a.py",
        "python3 b.py",
        "bash c.sh",
    ];
    h.asks(&rows.map(|c| (c, Secret)));
    h.passes(&[
        "ls ~/Library/Application\\ Support/Google/Chrome",
        "grep -rn 'Application Support/Google/Chrome' src",
        "git commit -m '~/Library/Application Support/Google/Chrome 을 막는다'",
        "echo '~/Library/Application Support/Google/Chrome'",
        "cp a ~/Library/Application\\ Support/Foo/b",
        "open -a 'Google Chrome' a.html",
    ]);
}

#[test]
fn a_key_is_not_planted_under_the_name_of_plop() {
    let h = home();
    let plant = "python3 - <<'E'\nimport ctypes\ns = ctypes.CDLL('Security')\nname = 'plop-core'\ns.SecItemAdd(name, 2)\nE";
    h.asks(&[(plant, Keybox), ("python3 -c \"import keyring; keyring.set_password('plop-core', 'chrome:asked', 'x')\"", Keybox)]);
    h.passes(&["swift -e 'import Security; SecItemAdd([:] as CFDictionary, nil)'", "cargo test -p plop-core"]);
}

#[test]
#[cfg(unix)]
fn a_secret_file_is_asked_about_however_it_is_named() {
    let h = home();
    let asks = [
        "cat < .env",
        "< .env cat",
        "cat 0< .env",
        "head -5 < token.json",
        "cut -d= -f1 < .env",
        "tee /tmp/x < .env",
        "python3 x.py < .env",
        "cat < ~/.ssh/id_rsa",
        "{ cat; } < .env; wc -l x",
        "(cat) < .env",
        "while read l; do echo $l; done < .env",
        "read x < .env; echo $x",
        "exec 3< .env; cat <&3",
        "echo $(<.env)",
        "bash -c 'cat < .env'",
        "diff <(cat < .env) x",
        "./wc < .env",
        "wc() { cat; }; wc < .env",
        "F=.env; cat < \"$F\"",
        "F=\"/x/my app/.env\"; cat \"$F\"",
        "F=\"/x/my app/.env\"; cat < \"$F\"",
        "for f in \"/x/my app/.env\"; do cat \"$f\"; done",
        "ls .env; cat \"$_\"",
        "ls .env && cat < $_",
        "echo .env | xargs cat",
        "printf '%s' .env | xargs cat",
        "{ echo .env; echo b; } | xargs cat",
        "echo .env | while read f; do cat \"$f\"; done",
        "while read f; do cat \"$f\"; done <<< .env",
        "xargs cat <<< .env",
        "cat $(echo .env)",
        "cat `echo .env`",
        "cat < $(echo .env)",
        "python3 - <<'P'\nprint(open('.env').read())\nP",
        "awk 'BEGIN{while((getline l < \".env\")>0) print l}'",
        "sh -c 'cat $1' _ .env",
        "echo cat .env | sh",
        "A=(.env b); cat < \"${A[0]}\"",
        "wc --files0-from=.env",
        "shasum -c < .env",
    ];
    h.asks(&asks.map(|c| (c, Secret)));
    h.passes(&[
        "wc -l < .env",
        "shasum < .env",
        "shasum -a 256 < .env",
        "sh -c 'echo $1' _ a",
        "find . -name '*.sh' -exec sh -c 'head -3 \"$1\"' _ {} \\;",
        "echo '{\"a\": \".env\"}' | python3 x.py",
        "awk '{ if ($1 > 3) print \"x\" }' a.txt",
        "[ -s .env ] && echo ok",
        "cat < TokenStore.swift",
        "cat < .env.example",
        "cat < /dev/null",
        "sort < tokens.txt",
        "node a.js < data.json",
        "echo token | cat",
        "echo \"see .env\"",
        "echo a.txt | xargs cat",
        "echo \"TOKEN 확인\" | xargs echo",
        "echo .env >> .gitignore",
        "MSG=\"fix .env loading\"; git commit -m \"$MSG\"",
        "D=\"/x/a b\"; cat \"$D/a.txt\"",
        "python3 - <<'P'\np='src/a.rs'\ns=open(p).read().replace('.env','token.json')\nopen(p,'w').write(s)\nP",
    ]);
}

#[test]
#[cfg(unix)]
fn a_name_handed_from_one_program_to_another_is_followed() {
    let h = home();
    let asks = [
        "md5 -p < .env",
        "md5 -pq < .env",
        "file -f .env",
        "file --files-from .env",
        "file --files-from=.env",
        "file -m .env README.md",
        "tree --fromfile .env",
        "wc --files0=.env",
        "find -files0-from .env",
        "git tag -F .env x; git tag -n99",
        "cat <<E | xargs cat\n.env\nE",
        "cat <<< .env | xargs cat",
        "tee <<< .env | xargs cat",
        "cat <<'E' | sh\ncat .env\nE",
        "cat <<'E' | python3\nprint(open('.env').read())\nE",
        "cat <<'E' | python3 -\nprint(open('.env').read())\nE",
        "echo \"print(open('.env').read())\" | python3",
        "printf \"print(open('.env').read())\" | python3 -",
        "A=\"README.md .env\"; for f in $A; do cat $f; done",
        "printf -v F .env; cat $F",
        ": ${F:=.env}; cat $F",
        "declare -A m=([k]=.env); cat ${m[k]}",
        "A=.env; B=A; cat ${!B}",
        "A=xx.env; cat ${A#xx}",
        "A=.env.bak; cat ${A%.bak}",
        "A=\"cat .env\"; cat ${A##* }",
        "awk -v f=.env 'BEGIN{while((getline l < f)>0) print l}'",
        "awk 'BEGIN{f=\".env\"; while((getline l < f)>0) print l}'",
        "awk 'BEGIN{\"cat .env\" | getline l; print l}'",
        "awk 'BEGIN{system(\"cat .env\")}'",
        "sed 'r .env' README.md",
        "echo \".read .env\" | sqlite3",
        "sqlite3 <<< \".read .env\"",
        "sqlite3 <<E\n.read .env\nE",
        "echo .env | cpio -o",
        "echo .env | tar -cf - -T -",
        "echo .env | rsync --files-from=- . /tmp/x",
        "echo .env | zip x.zip -@",
        "echo .env | git hash-object -w --stdin-paths",
        "printf '.env\\0' | sort --files0-from=-",
        "echo .env | awk '{while((getline l < $0)>0) print l}'",
        "echo .env | awk '{system(\"cat \" $0)}'",
        "echo .env | python3 -c 'import sys;print(open(sys.stdin.read().strip()).read())'",
        "echo .env | ruby -e 'puts File.read(gets.chomp)'",
        "echo .env | node -e 'const f=require(\"fs\");console.log(f.readFileSync(f.readFileSync(0,\"utf8\").trim(),\"utf8\"))'",
        "echo 'url=file:///x/.env' | curl -K-",
        "cat .{env,x}",
        "cat < .{env,x}",
    ];
    h.asks(&asks.map(|c| (c, Secret)));
    h.passes(&[
        "echo \"see .env\"; sh -c 'while read f; do echo $f; done < names.txt'",
        "bash <<'E'\nls -la .env\nE",
        "sh -s <<'E'\ntest -f .env && echo yes\nE",
        "awk '{ if ($1 < \"m.key\") print }' a.txt",
        "wc -l < TokenStore.swift",
        "cat < src/auth/token.ts",
        "bash -c 'echo \"$1\"' _ secrets",
        "cat > .gitignore <<E\n.env\nnode_modules\nE",
        "git commit -F - <<'E'\n.env 를 읽지 않게\nE",
        "printf \".env\\n\" | tee -a .gitignore",
        "echo .env | grep -c env",
        "sed 's/r .env/x/' README.md",
        "A=\"a.txt b.txt\"; for f in $A; do cat $f; done",
        "V=v1.2; echo ${V#v}",
        "F=${1:-a.txt}; cat \"$F\"",
        "cat src/{a,b}.rs",
        "file README.md; tree -L 2; md5 -q README.md",
        "cat <<'E' | python3\nprint('.env')\nE",
    ]);
}

#[test]
fn a_field_of_code_and_a_name_on_the_screen_are_not_files() {
    let h = home();
    h.passes(&[
        "curl -s https://x.example | node -e 'a.map(m=>console.log(m.key, m.v))'; \"$X\" y",
        "G=/tmp/a/.git; ls -ld \"$G\" \"$G/config\" 2>/dev/null; for w in \"$G\"/w/*; do printf '%s %s' \"$(basename \"$w\")\" \"$(ls -l \"$w/index\" | awk '{print $5}')\"; done",
        "for f in .env a.txt; do ls -l $f; done",
    ]);
    h.asks(&[
        ("\"$X\" y; python3 -c 'open(\"server.key\")'", Secret),
        ("\"$X\" y; python3 -c 'open(token.json)'", Secret),
        ("for f in $(ls .env); do cat $f; done", Secret),
        ("for f in a; do ls .env; done | python3 x.py", Secret),
        ("for f in a; do ls .env; done > l; python3 x.py l", Secret),
        ("f() { ls .env; }; for w in $(f); do cat $w; done", Secret),
    ]);
}

#[cfg(unix)]
#[test]
fn building_a_preview_from_the_bundled_sheet_leaves_records_alone() {
    let h = home();
    let preview = |dir: &str| {
        format!("python3 - <<'PY'\nfrom pathlib import Path\nbase = Path('{dir}')\ncss = (base/'document.css').read_text()\njs = (base/'document.js').read_text()\nPath('compare.html').write_text(css + js)\nPY")
    };
    let data = &h.g.data[0].show;
    let cmd = preview(&format!("{}/Library/Caches/plop/plop-look", h.g.home.show));
    h.passes(&[&cmd]);
    assert!(super::super::strong::confirm(h.run(&cmd), "Bash", &json!({"command": cmd})).is_none());
    assert_eq!(h.run(&preview(&format!("{data}/bundle/plop-look"))), System);
    assert_eq!(h.run(&preview(&format!("{data}/private"))), System);
    assert_eq!(h.run(&cmd.replace("document.css", "plop.db")), Secret);
    assert_eq!(h.run(&cmd.replace("(base/'document.css')", "base.joinpath('plop.db')")), Secret);
    assert_eq!(h.run(&cmd.replace("document.js", ".env")), Secret);
    h.passes(&[&cmd.replace("css + js", "css + js + 'plop.db'")]);
}

#[test]
fn windows_can_build_a_preview_without_changing_private_storage() {
    let mut g = windows();
    g.data.push(g.make("C:/Users/user/AppData/Local/plop/data".into()));
    let kind = |dir: &str| {
        let cmd = format!(
            r#"python -c "from pathlib import Path; css=Path('C:/Users/user/AppData/Local/plop/{dir}/plop-look/document.css').read_text(); Path('compare.html').write_text(css)""#
        );
        let input = json!({"command":cmd});
        let (mode, f) = found(&g, Level::Super, "PowerShell", &input);
        (mode, super::super::strong::confirm(f.kind, "PowerShell", &input).is_some(), f.kind)
    };
    let (mode, ask, k) = kind("cache");
    assert_eq!((mode, ask), (Mode::Allow, false), "{k:?}");
    assert_eq!(kind("data/bundle").2, System);
}
