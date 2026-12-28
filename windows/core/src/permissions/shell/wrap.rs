//! 다른 명령을 앞에서 감싸 돌리는 프로그램(env, sudo, timeout …)의 안쪽 찾기.
use super::{add, base, literal, opts, progs, read, No, Prog, Read, Scan, Shell};

/// xargs, env, timeout, sudo … 뒤에 오는 진짜 명령.
pub fn wrapped(out: &mut Scan, name: &str, args: &[String], depth: u8) -> Read<()> {
    let number = |s: &str| s.trim_end_matches(['s', 'm', 'h', 'd']).parse::<f64>().is_ok();
    let value = |a: &str| match name {
        "xargs" => matches!(a, "-I" | "-n" | "-P" | "-L" | "-d" | "-E" | "-s" | "-a" | "--arg-file" | "--max-args" | "--max-procs"),
        "env" => matches!(a, "-u" | "--unset" | "-C" | "--chdir"),
        "sudo" | "gsudo" | "doas" => matches!(a, "-u" | "-g" | "-h" | "-p" | "-C" | "--user" | "--group"),
        "taskpolicy" => matches!(a, "-c" | "-d" | "-g" | "-t" | "-l" | "-p"),
        "sandbox-exec" => matches!(a, "-f" | "-n" | "-p" | "-D"),
        "lockf" => a == "-t",
        "flock" => matches!(a, "-w" | "-E" | "--timeout" | "--wait" | "--conflict-exit-code"),
        "caffeinate" => matches!(a, "-t" | "-w"),
        "arch" => a == "-arch" || a == "-e" || a == "-d",
        "nice" => a == "-n",
        "timeout" => matches!(a, "-k" | "-s" | "--signal" | "--kill-after"),
        _ => false,
    };
    let mut k = 0;
    while k < args.len() {
        let a = args[k].as_str();
        if let Some(glued) = a.strip_prefix("--split-string").or_else(|| a.strip_prefix("-S")).filter(|_| name == "env") {
            // 글 한 덩이를 명령으로 푼다
            let text = [&[glued.trim_start_matches('=').to_string()][..], &args[k + 1..]].concat().join(" ");
            return read(Shell::Bash, text.trim(), depth + 1, out);
        }
        let name_of = a.split_once('=').map(|(n, _)| n).filter(|n| !n.is_empty() && n.chars().all(|c| c.is_ascii_alphanumeric() || c == '_'));
        let assign = name_of.is_some();
        if let Some(text) = name_of.filter(|n| opts::runs_kept(n)).and_then(|n| opts::kept(&a[n.len() + 1..])) {
            read(Shell::Bash, text, depth + 1, out)?;
        }
        out.shifty |= name_of.is_some_and(super::shifts) && !value(a); // env HOME=/x sh -c '… ~/a'
                                                                       // env -C 폴더 명령: 그 폴더로 옮겨 가서 돈다
        let into = match a {
            "-C" | "--chdir" => args.get(k + 1).map(String::as_str),
            _ => a.strip_prefix("--chdir=").or_else(|| a.strip_prefix("-C")),
        };
        if let Some(to) = into.filter(|_| name == "env") {
            out.progs.push(Prog { name: "cd".into(), args: vec![to.into()], head: "cd".into(), deep: true, handed: false });
        }
        if value(a) {
            k += 2;
        } else if a.starts_with('-') || assign || number(a) {
            k += 1;
        } else {
            break;
        }
    }
    if matches!(name, "lockf" | "flock") {
        k += 1; // 자물쇠로 쓰는 파일
        if args.get(k).is_some_and(|a| a == "-c") {
            return read(Shell::Bash, args.get(k + 1).ok_or(No)?, depth + 1, out);
        }
    }
    let rest = args.get(k..).unwrap_or(&[]);
    // 짐작한 자리가 틀려도 위험한 이름은 놓치지 않게 뒤쪽 낱말도 본다
    for (i, a) in rest.iter().enumerate().skip(1) {
        let b = base(a);
        if progs::DELETE.has(&b) && literal(a) {
            out.progs.push(Prog { name: b, args: rest[i + 1..].to_vec(), head: a.clone(), deep: true, handed: false });
        }
    }
    if rest.is_empty() {
        return Ok(());
    }
    add(out, rest, depth + 1)
}

/// 껍질에 -c 로 준 글의 자리. -lc 나 -cx 처럼 묶어 적기도 하고, -c 와 글 사이에 다른 표시가 오기도 한다(bash -c -- '글').
pub fn told(args: &[String]) -> Option<usize> {
    let flag = |a: &str| a.len() > 1 && a.starts_with(['-', '+']);
    let (mut k, mut c) = (0, false);
    while let Some(a) = args.get(k).filter(|a| flag(a)) {
        k += 1;
        if a == "--" {
            break;
        }
        let long = a.starts_with("--");
        c |= !long && a.starts_with('-') && a.contains('c');
        // 값을 받는 표시: -o pipefail, --rcfile 파일
        k += usize::from(!long && a.contains(['o', 'O']) || matches!(a.as_str(), "--rcfile" | "--init-file"));
    }
    c.then_some(k)
}

/// uv run [표시 …] 명령 … · uv run a.py
pub fn uv(out: &mut Scan, args: &[String], depth: u8) -> Read<()> {
    let mut k = 0;
    while let Some(a) = args.get(k).filter(|a| a.starts_with('-')) {
        k += if matches!(a.as_str(), "--with" | "--python" | "-p" | "--project" | "--directory" | "--group" | "--extra" | "--env-file") { 2 } else { 1 };
    }
    let rest = args.get(k..).unwrap_or(&[]);
    match rest.first() {
        Some(f) if f.ends_with(".py") => add(out, &[&["python3".to_string()][..], rest].concat(), depth + 1),
        _ => add(out, rest, depth + 1),
    }
}
