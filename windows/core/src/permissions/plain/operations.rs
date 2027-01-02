//! 프로그램 이름만으로 구분할 수 없는 일. 같은 해석을 권한 카드와 진행 기록에 쓴다.
use super::*;
use crate::permissions::shell::{
    progs::{git_args, plain},
    Prog,
};
use crate::permissions::web;

pub(super) struct Operation {
    pub step: &'static str,
    pub question: &'static str,
    pub target: String,
    note: &'static str,
}

fn op(step: &'static str, question: &'static str, target: &str) -> Operation {
    Operation { step, question, target: crate::store::scrub(&one_line(target), 140), note: "" }
}

impl Operation {
    fn note(mut self, text: &'static str) -> Self {
        self.note = text;
        self
    }

    pub(super) fn ask(self) -> Plain {
        let delete = self.step.ends_with("지우기");
        let rank = if delete {
            93
        } else if self.step.ends_with("보기") {
            10
        } else if self.step.ends_with("되돌리기") {
            75
        } else {
            40
        };
        let note = if self.note.is_empty() && delete { "되돌리기 어려워요." } else { self.note };
        Plain::cmd(rank, self.question, rows(&[(if delete { "지울 항목" } else { "대상" }, &self.target)], note))
    }
}

fn option<'a>(args: &'a [String], flags: &[&str]) -> Option<&'a str> {
    args.iter().enumerate().find_map(|(i, a)| {
        if flags.contains(&a.as_str()) {
            return args.get(i + 1).map(String::as_str);
        }
        a.split_once('=').filter(|(f, _)| flags.contains(f)).map(|(_, v)| v)
    })
}

fn git(args: &[String]) -> Option<Operation> {
    let (verb, args) = args.split_first()?;
    let words = plain(args);
    let first = words.first().copied().unwrap_or("");
    let has = |flags: &[&str]| args.iter().take_while(|a| *a != "--").any(|a| flags.contains(&a.as_str()));
    let new = match verb.as_str() {
        "checkout" => option(args, &["-b", "-B"]),
        "switch" => option(args, &["-c", "-C", "--create", "--force-create"]),
        _ => None,
    };
    if let Some(name) = new {
        return Some(op("새 코드 버전 만들기", "새 코드 버전을 만들어도 될까요?", name));
    }
    let staged = has(&["--staged", "-S", "-SW", "-WS"]);
    let work = has(&["--worktree", "-W", "-SW", "-WS"]);
    let target = args.iter().position(|a| a == "--").map_or_else(|| words.join(", "), |i| args[i + 1..].join(", "));
    Some(match verb.as_str() {
        "merge" if has(&["--abort"]) => op("코드 합치기 취소하기", "코드 합치기를 취소해도 될까요?", ""),
        "merge" if has(&["--continue"]) => op("코드 합치기 계속하기", "코드 합치기를 계속해도 될까요?", ""),
        "merge" | "rebase" | "cherry-pick" if has(&["--quit"]) => {
            op("진행 중인 코드 작업 끝내기", "진행 중인 코드 작업을 끝내도 될까요?", "").note("현재 파일은 그대로 남아요.")
        }
        "rebase" | "cherry-pick" | "revert" if has(&["--abort"]) => op("진행 중인 코드 작업 취소하기", "진행 중인 코드 작업을 취소해도 될까요?", ""),
        "rebase" | "cherry-pick" | "revert" if has(&["--continue"]) => op("진행 중인 코드 작업 계속하기", "진행 중인 코드 작업을 계속해도 될까요?", ""),
        "rebase" | "cherry-pick" | "revert" if has(&["--skip"]) => op("현재 변경 건너뛰기", "현재 변경을 건너뛰어도 될까요?", ""),
        "restore" if staged && !work && option(args, &["--source", "-s"]).is_some() => {
            op("기록할 내용 바꾸기", "기록할 내용을 바꿔도 될까요?", &target).note("현재 파일은 그대로 남아요.")
        }
        "restore" if staged && !work => op("기록할 파일에서 제외하기", "기록할 파일에서 제외해도 될까요?", &target).note("파일의 변경 내용은 그대로 남아요."),
        "restore" => op("파일을 이전 내용으로 되돌리기", "파일을 이전 내용으로 되돌려도 될까요?", &target).note("저장하지 않은 변경 내용이 사라질 수 있어요."),
        "stash" if first == "drop" => {
            let target = match words.get(1).copied() {
                None | Some("stash@{0}" | "0") => "가장 최근에 보관한 내용",
                Some(item) => item,
            };
            op("임시 보관한 변경 내용 지우기", "임시 보관한 변경 내용을 지워도 될까요?", target)
        }
        "stash" if first == "clear" => op("임시 보관한 변경 내용 모두 지우기", "임시 보관한 변경 내용을 모두 지워도 될까요?", ""),
        "stash" if matches!(first, "pop" | "apply") => {
            op("임시 보관한 변경 내용 적용하기", "임시 보관한 변경 내용을 적용해도 될까요?", words.get(1).copied().unwrap_or("가장 최근에 보관한 내용"))
                .note(if first == "pop" { "적용하면 임시 보관 목록에서 빠져요." } else { "" })
        }
        "stash" if matches!(first, "show" | "list") => op("임시 보관한 변경 내용 보기", "임시 보관한 변경 내용을 봐도 될까요?", ""),
        "tag" if has(&["-d", "--delete"]) => op("버전 이름 지우기", "버전 이름을 지워도 될까요?", &words.join(", ")),
        "tag" if first.is_empty() || has(&["-l", "--list", "-n", "--contains"]) => op("버전 이름 보기", "버전 이름을 봐도 될까요?", first),
        "tag" if !has(&["-v", "--verify"]) => op("버전에 이름 붙이기", "버전에 이름을 붙여도 될까요?", first),
        "branch" if has(&["-d", "-D", "--delete"]) => op("코드 버전 지우기", "코드 버전을 지워도 될까요?", &words.join(", ")),
        "branch" if !first.is_empty() && !args.iter().any(|a| a.starts_with('-')) => op("새 코드 버전 만들기", "새 코드 버전을 만들어도 될까요?", first),
        "rm" if has(&["--cached"]) => op("기록할 파일에서 제외하기", "기록할 파일에서 제외해도 될까요?", &words.join(", ")).note("파일은 그대로 남아요."),
        "rm" => op("파일을 지우고 기록에서 제외하기", "파일을 지우고 기록에서 제외해도 될까요?", &words.join(", ")).note("파일도 함께 지워져요."),
        "prune" => op("쓰지 않는 코드 기록 지우기", "쓰지 않는 코드 기록을 지워도 될까요?", ""),
        "worktree" if first == "prune" => op("쓰지 않는 작업 폴더 기록 지우기", "쓰지 않는 작업 폴더 기록을 지워도 될까요?", ""),
        "worktree" if first == "remove" => op("작업 폴더 지우기", "작업 폴더를 지워도 될까요?", words.get(1).copied().unwrap_or("")),
        "remote" if matches!(first, "remove" | "rm") => op("저장소 연결 끊기", "저장소 연결을 해제해도 될까요?", words.get(1).copied().unwrap_or("")),
        _ => return None,
    })
}

fn docker(args: &[String], compose: bool) -> Option<Operation> {
    let mut words = args.iter().map(String::as_str).peekable();
    while let Some(flag) = words.next_if(|a| a.starts_with('-')) {
        if matches!(
            flag,
            "--context" | "--config" | "-H" | "--host" | "-c" | "-f" | "--file" | "-p" | "--project-name" | "--profile" | "--env-file" | "--project-directory"
        ) {
            words.next();
        }
    }
    let group = words.next_if(|s| matches!(*s, "image" | "container" | "system" | "volume" | "network" | "builder" | "buildx" | "compose")).unwrap_or("");
    let compose = compose || group == "compose";
    if compose {
        while let Some(flag) = words.next_if(|a| a.starts_with('-')) {
            if matches!(flag, "-f" | "--file" | "-p" | "--project-name" | "--profile" | "--env-file" | "--project-directory") {
                words.next();
            }
        }
    }
    let action = words.next()?;
    let volumes = words.clone().any(|a| matches!(a, "-v" | "--volumes"));
    let mut targets = Vec::new();
    while let Some(a) = words.next() {
        if matches!(
            a,
            "--name"
                | "--env"
                | "-e"
                | "-p"
                | "--publish"
                | "-v"
                | "--volume"
                | "--mount"
                | "--network"
                | "--user"
                | "-u"
                | "-w"
                | "--workdir"
                | "--entrypoint"
                | "--platform"
                | "--env-file"
                | "--label"
                | "--restart"
                | "--filter"
                | "--build-arg"
                | "-t"
                | "--tag"
                | "--file"
        ) && !(a == "-t" && action != "build" || a == "-v" && action == "down")
        {
            words.next();
        } else if !a.starts_with('-') {
            targets.push(a);
            if matches!(action, "run" | "create" | "exec") {
                break;
            }
        }
    }
    let mut target = targets.join(", ");
    if compose && target.is_empty() {
        target = option(args, &["-p", "--project-name", "-f", "--file"]).unwrap_or("현재 프로젝트").into();
    }
    Some(match action {
        "down" if compose && volumes => op("개발용 프로그램과 저장 공간 지우기", "개발용 프로그램을 중지하고 저장 공간도 지워도 될까요?", &target)
            .note("프로그램과 함께 저장한 자료도 지워져요."),
        "down" if compose => op("개발용 프로그램 중지하고 지우기", "개발용 프로그램을 중지하고 지워도 될까요?", &target),
        "restart" => op("개발용 프로그램 다시 시작하기", "개발용 프로그램을 다시 시작해도 될까요?", &target),
        "run" | "start" | "exec" | "up" => op("개발용 프로그램 실행하기", "개발용 프로그램을 실행해도 될까요?", &target),
        "stop" | "kill" => op("개발용 프로그램 중지하기", "개발용 프로그램을 중지해도 될까요?", &target),
        "build" => op("프로그램 실행 환경 만들기", "프로그램 실행 환경을 만들어도 될까요?", option(args, &["-t", "--tag"]).unwrap_or(&target)),
        "pull" => op("프로그램 실행 환경 받기", "프로그램 실행 환경을 받아도 될까요?", &target),
        "prune" => {
            let what = match group {
                "volume" => "쓰지 않는 저장 공간",
                "image" => "쓰지 않는 프로그램 실행 환경",
                "container" => "중지된 개발용 프로그램",
                "network" => "쓰지 않는 네트워크",
                "builder" | "buildx" => "앱을 만들 때 생긴 임시 파일",
                _ => "중지된 프로그램과 쓰지 않는 실행 환경",
            };
            op("쓰지 않는 개발 자료 지우기", "쓰지 않는 개발 자료를 지워도 될까요?", what)
        }
        "rmi" | "rm" | "remove" if action == "rmi" || group == "image" => op("프로그램 실행 환경 지우기", "프로그램 실행 환경을 지워도 될까요?", &target),
        "rm" | "remove" if group == "volume" => op("저장 공간 지우기", "저장 공간을 지워도 될까요?", &target),
        "rm" | "remove" if group == "network" => op("네트워크 지우기", "네트워크를 지워도 될까요?", &target),
        "rm" | "remove" => op("개발용 프로그램 지우기", "개발용 프로그램을 지워도 될까요?", &target),
        _ => return None,
    })
}

fn archive(args: &[String]) -> Option<Operation> {
    let mut mode = "";
    let mut file = "";
    let mut words = args.iter().enumerate();
    while let Some((i, arg)) = words.next() {
        match arg.as_str() {
            "--create" => mode = "c",
            "--extract" | "--get" => mode = "x",
            "--list" => mode = "t",
            "--delete" => mode = "d",
            "-C" | "--directory" | "-T" | "--files-from" => {
                words.next();
            }
            "--file" => file = words.next()?.1,
            a if a.starts_with("--file=") => file = &a[7..],
            a if !a.starts_with("--") && (a.starts_with('-') || i == 0) => {
                let (flags, value) = a.split_once('f').unwrap_or((a, ""));
                if flags.contains('c') {
                    mode = "c";
                }
                if flags.contains('x') {
                    mode = "x";
                }
                if flags.contains('t') {
                    mode = "t";
                }
                if a.contains('f') {
                    file = if value.is_empty() { words.next()?.1 } else { value };
                }
            }
            _ => {}
        }
    }
    let mut target = if file.is_empty() || file == "-" { plain(args).join(", ") } else { file.into() };
    if let Some(folder) = option(args, &["-C", "--directory"]).filter(|_| mode == "x") {
        target = format!("{target} → {folder}");
    }
    Some(match mode {
        "c" => op("압축 파일 만들기", "압축 파일을 만들어도 될까요?", &target),
        "x" => op("압축 풀기", "압축을 풀어도 될까요?", &target).note("같은 이름의 파일이 있으면 기존 내용을 덮어쓸 수 있어요."),
        "t" => op("압축 파일 목록 보기", "압축 파일 목록을 봐도 될까요?", &target),
        "d" => op("압축 파일에서 항목 지우기", "압축 파일에서 항목을 지워도 될까요?", &target),
        _ => return None,
    })
}

// 문자열 안의 ;, WHERE, 주석 속의 삭제 예시는 실제 명령이 아니다.
fn statements(query: &str) -> Vec<String> {
    static TOKEN: LazyLock<Regex> =
        LazyLock::new(|| Regex::new(r#"(?s)'(?:''|\\.|[^'\\])*'|"(?:""|[^"])*"|\x60[^\x60]*\x60|--[^\n]*|/\*.*?\*/|;|[^'";\x60/-]+|."#).unwrap());
    let mut result = vec![];
    let mut stmt = String::new();
    for item in TOKEN.find_iter(query).map(|m| m.as_str()) {
        if item == ";" {
            result.push(std::mem::take(&mut stmt));
        } else if item.starts_with("--") || item.starts_with("/*") {
            stmt.push(' ');
        } else if item.starts_with('\'') {
            stmt.push_str("''");
        } else {
            stmt.push_str(item);
        }
    }
    result.push(stmt);
    result
}

fn deletion(query: &str) -> Option<Operation> {
    static DELETE: LazyLock<Regex> =
        LazyLock::new(|| Regex::new(r"(?i)^\s*(delete\s+from|drop\s+(?:table|database)|truncate(?:\s+table)?)\s+(?:if\s+exists\s+)?(?:only\s+)?").unwrap());
    static NAME: LazyLock<Regex> =
        LazyLock::new(|| Regex::new(r#"^(?:"[^"]+"|\x60[^\x60]+\x60|\[[^\]]+\]|[\w$-]+)(?:\.(?:"[^"]+"|\x60[^\x60]+\x60|\[[^\]]+\]|[\w$-]+))*"#).unwrap());
    static WHERE: LazyLock<Regex> = LazyLock::new(|| Regex::new(r"(?i)\b(?:where|limit)\b").unwrap());
    let hit = DELETE.captures(query)?;
    let action = hit[1].to_ascii_lowercase();
    let mut rest = &query[hit.get(0)?.end()..];
    let mut names = vec![];
    while let Some(name) = NAME.find(rest) {
        names.push(name.as_str().trim_matches(['"', '\x60', '[', ']']));
        rest = rest[name.end()..].trim_start();
        let Some(next) = rest.strip_prefix(',') else { break };
        rest = next.trim_start();
    }
    let target = &names.join(", ");
    Some(if action.ends_with("database") {
        op("데이터베이스 지우기", "데이터베이스를 지워도 될까요?", target)
    } else if action.starts_with("drop") {
        op("자료 표 지우기", "자료 표를 지워도 될까요?", target).note("표 안의 자료도 모두 지워져요.")
    } else if action.starts_with("truncate") || !WHERE.is_match(rest) {
        op("자료 모두 지우기", "표의 자료를 모두 지워도 될까요?", target)
    } else {
        op("자료 지우기", "조건에 맞는 자료를 지워도 될까요?", target)
    })
}

pub(super) fn sql(query: &str) -> Option<Operation> {
    let mut ops = statements(query).iter().filter_map(|s| deletion(s)).collect::<Vec<_>>();
    let first = ops.first()?;
    if ops.len() == 1 {
        return ops.pop();
    }
    let same = ops.iter().all(|o| o.step == first.step);
    let mut summary = if same {
        op(first.step, first.question, "").note(first.note)
    } else if ops.iter().any(|o| o.step == "자료 표 지우기") && !ops.iter().any(|o| o.step == "데이터베이스 지우기") {
        op("자료와 표 지우기", "자료와 표를 지워도 될까요?", "")
    } else {
        op("여러 항목 지우기", "여러 항목을 지워도 될까요?", "")
    };
    summary.target = ops.iter().map(|o| if same { o.target.clone() } else { format!("{}: {}", o.step, o.target) }).collect::<Vec<_>>().join(" · ");
    Some(summary)
}

fn database(p: &Prog) -> Option<Operation> {
    let args = &p.args;
    let sqlite = p.name == "sqlite3";
    let mysql = matches!(p.name.as_str(), "mysql" | "mariadb");
    let flags = if mysql { ["-e", "--execute"] } else { ["-c", "--command"] };
    let mut statements = vec![];
    let mut words = args.iter().map(String::as_str);
    while let Some(arg) = words.next() {
        if sqlite {
            if !arg.starts_with('-') {
                statements.push(arg);
            }
        } else if flags.contains(&arg) {
            statements.push(words.next().unwrap_or(""));
        } else if let Some(v) = arg.strip_prefix(flags[0]).or_else(|| arg.strip_prefix(flags[1])?.strip_prefix('=')) {
            statements.push(v);
        }
    }
    let mut op = sql(&statements.join(";"))?;
    let db = if sqlite {
        plain(args).first().copied()
    } else {
        let flags = if mysql { ["-D", "--database"] } else { ["-d", "--dbname"] };
        option(args, &flags).or_else(|| args.first().filter(|s| !s.starts_with('-')).map(String::as_str))
    };
    if let Some(name) = db.filter(|s| !s.is_empty() && !s.contains([':', '=', '@', ' '])) {
        op.target = format!("{} · {}", crate::store::scrub(name, 70), op.target);
    }
    Some(op)
}

pub(super) fn download(p: &Prog) -> Option<String> {
    let output = match p.name.as_str() {
        "wget" if !p.args.iter().any(|a| a == "--spider") => option(&p.args, &["-O", "--output-document"]),
        "curl" if p.args.iter().any(|a| matches!(a.as_str(), "-O" | "--remote-name" | "-o" | "--output") || a.starts_with("--output=")) => {
            option(&p.args, &["-o", "--output"])
        }
        _ => return None,
    };
    if output == Some("-") || web::posts(p) {
        return None;
    }
    let url = p.args.iter().find(|s| s.contains("://")).map_or("", String::as_str);
    let path = url.split(['?', '#']).next()?.split_once("://").and_then(|(_, p)| p.split_once('/')).map_or("", |(_, v)| v);
    Some(crate::store::scrub(output.unwrap_or_else(|| path.rsplit('/').next().unwrap_or("")), 120))
}

pub(super) fn operation(p: &Prog) -> Option<Operation> {
    match p.name.as_str() {
        "git" => git(&git_args(&p.args)),
        "docker" | "docker-compose" => docker(&p.args, p.name == "docker-compose"),
        "make" | "gmake" if !progs::deploys(p) && plain(&p.args).iter().any(|s| matches!(*s, "clean" | "distclean" | "mrproper")) => {
            Some(op("앱을 만들 때 생긴 파일 지우기", "앱을 만들 때 생긴 파일을 지워도 될까요?", "현재 프로젝트"))
        }
        "tar" | "bsdtar" | "gtar" => archive(&p.args),
        "sqlite3" | "psql" | "mysql" | "mariadb" => database(p),
        _ => None,
    }
}

pub(in crate::permissions) fn step(p: &Prog) -> Option<&'static str> {
    let args = &p.args;
    match p.name.as_str() {
        "git" if git::deletes_version(args) => Some("저장소의 코드 버전 지우기"),
        "git" if git::checks_out_files(&git_args(args)) => Some("파일을 이전 내용으로 되돌리기"),
        "scp" | "pscp" | "sftp" | "psftp" | "rsync" => sends::transfer(p).map(|(step, _)| step),
        _ if progs::deploys(p) => Some("인터넷에 새 버전 올리기"),
        "make" | "gmake" if plain(args).iter().any(|s| s.starts_with("test")) => Some("테스트 실행하기"),
        "gh" => git::gh_step(args),
        "npm" | "pnpm" | "yarn" | "bun" | "cargo" | "swift" | "go" | "dotnet" | "npx" => match plain(args).as_slice() {
            ["run" | "run-script" | "exec", task, ..] | [task, ..] if *task == "build" || task.starts_with("build:") => Some("앱 만들기"),
            ["run" | "run-script" | "exec", task, ..] | [task, ..] if *task == "test" || task.starts_with("test:") => Some("테스트 실행하기"),
            _ => None,
        },
        "wget" | "curl" if download(p).is_some() => Some("파일 받기"),
        _ => operation(p).map(|o| o.step),
    }
}
