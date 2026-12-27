//! 명령이 어디까지 닿는가: 비밀 자리, 운영 서버 폴더, plop 자신, 시스템 자리.
use super::command::{args_of, Desk, Line, REGISTRY};
use super::look;
use super::place::{Ground, Spot};
use super::shell::progs::{self, has};
use super::shell::{Prog, Scan};
use super::touch::{self, Walk};
use super::words::*;

/// 변수나 .. 로 돌려 적은 비밀 자리도 편 길로 다시 본다.
pub fn secret_spots(d: &Desk, l: &Line) -> bool {
    let mut walk = Walk::new(d.g, l.res, d.cwd);
    l.res.progs.iter().any(|p| {
        walk.go(p);
        let folder = walk.here().is_some_and(|c| touch::is_cd(p) && secret(&c.show));
        folder
            || !matches!(p.name.as_str(), "echo" | "printf" | "write-output" | "write-host")
                && args_of(p, l.res)
                    .filter(|a| a.contains(['/', '\\', '~', '$', '%']) && !progs::left_out(p, a))
                    .any(|a| walk.spots(a, p.deep).is_some_and(|v| v.iter().any(|s| secret(&s.show))))
    })
}

/// 운영 서버 폴더를 고칠 수 있는 명령인가. 읽기만 하거나 코드 글에 길이 글자로만 나오는 것은 치지 않는다.
pub fn blocked_touch(g: &Ground, l: &Line) -> bool {
    if l.res.writes.iter().any(|w| g.blocked_in(&w.path)) || l.touch.paths.iter().any(|p| g.blocked_in(&p.show)) {
        return true;
    }
    let mut there = false;
    for p in &l.res.progs {
        if touch::is_cd(p) {
            there = p.args.iter().any(|a| g.blocked_in(a));
        } else if progs::reads(p) {
        } else if has(progs::CODERS, &p.name) && p.args.iter().any(|a| progs::inline_flag(a)) {
            let code = p.args.join(" ");
            if (g.blocked_in(&code) || there) && WRITE_CODE.is_match(&code) {
                return true;
            }
        } else if there || p.args.iter().any(|a| g.blocked_in(a)) {
            return true;
        }
    }
    l.res.fed && WRITE_CODE.is_match(l.text)
}

/// plop 폴더 안으로 들어가서(cd) 무언가를 바꾸는 프로그램을 돌리거나, 인자로 그 자리를 주는가. (자료, 코드)
pub fn inside_plop(d: &Desk, res: &Scan) -> (bool, bool) {
    let (mut data, mut code) = (false, false);
    reach(d, res, |p, s| {
        let (a, b) = d.g.plop(s);
        data |= a && !(runs(p) && d.g.lends(s));
        code |= b;
    });
    (data, code)
}

/// 파일을 받아 돌리는 프로그램인가(python, bash, osascript …).
fn runs(p: &Prog) -> bool {
    [progs::CODERS, progs::SHELLS, progs::HOSTS].iter().any(|list| has(*list, &p.name))
}

/// 무언가를 바꾸는 프로그램이 도는 폴더와, 인자로 받은 자리들.
pub fn reach(d: &Desk, res: &Scan, mut each: impl FnMut(&Prog, &Spot)) {
    let mut walk = Walk::new(d.g, res, d.cwd);
    for p in &res.progs {
        let mut note = |s: &Spot| each(p, s);
        walk.go(p);
        if has(progs::QUIET, &p.name) || progs::reads(p) {
            continue;
        }
        walk.here().into_iter().for_each(&mut note);
        let args = if d.close.is_some() { look::changed_args(p) } else { p.args.iter().filter(|a| !a.starts_with('-') && a.len() < 300).collect() };
        for a in &args {
            walk.spots(a, p.deep).iter().flatten().for_each(&mut note);
        }
        // tar -C 폴더 이름 은 그 폴더 안의 이름이다
        for (_, dir) in p.args.iter().zip(p.args.iter().skip(1)).filter(|(k, _)| matches!(k.as_str(), "-C" | "--directory")) {
            args.iter().for_each(|a| walk.spots(&format!("{dir}/{a}"), p.deep).iter().flatten().for_each(&mut note));
        }
    }
}

/// 무언가를 바꾸는 프로그램의 인자에 시스템 자리가 보이는가(sed -i ~/.bashrc 같은 것).
pub fn touches_system(d: &Desk, res: &Scan) -> bool {
    let mut walk = Walk::new(d.g, res, d.cwd);
    res.progs.iter().any(|p| {
        walk.go(p);
        if has(progs::QUIET, &p.name) || has(progs::FILERS, &p.name) || progs::reads(p) || has(progs::WEB, &p.name) {
            return false;
        }
        p.args.iter().filter(|a| !a.starts_with('-') && a.len() < 300 && a.contains(['/', '\\', '~', ':'])).any(|a| {
            let switch = a.starts_with('/') && !a[1..].contains(['/', '\\']) && d.g.style == super::place::Style::Windows;
            !switch
                && !a.contains("://")
                && !REGISTRY.is_match(a)
                && walk.spots(a, p.deep).is_some_and(|v| v.iter().any(|s| d.g.system(s, false) && !(d.close.is_some() && look::calm(s, true))))
        })
    })
}
