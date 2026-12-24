//! 가벼운 PC 바꾸기: 번호나 이름으로 프로그램 끄기, 내 계정의 설정 값(HKCU) 바꾸기, 서비스 켜고 멈추기.
//! 대상마다 이름표를 붙여 처음 한 번만 묻는다. 이름표를 붙일 수 없으면 None(매번 묻기).
use super::life::{proc_name, vital_name};
use super::place::Ground;
use super::shell::progs::{self, params, plain};
use super::shell::{base, Prog, Scan, JOIN};
use regex::Regex;
use std::sync::LazyLock;

/// 켤 때 저절로 돌거나 보안, 네트워크, 로그인을 정하는 자리. 매번 묻는다.
static DEEP_KEY: LazyLock<Regex> = LazyLock::new(|| {
    Regex::new(r"(?i)\\(Run|RunOnce|RunOnceEx|Policies|Winlogon|Shell Folders|User Shell Folders|Internet Settings|Windows Defender|Environment|Command Processor|Classes|Protocols|Associations|StartupApproved|Image File Execution Options|CLSID|Session Manager|AppInit_DLLs|Cryptography|SystemCertificates)(\\|$)").unwrap()
});

fn off(name: &str) -> String {
    format!("{}{name} 끄기", pc!("PC:"))
}

fn by_id(g: &Ground, id: &str) -> Option<String> {
    let name = proc_name(g, id.parse().ok()?).unwrap_or("이미 꺼진 것".into());
    (!name.is_empty()).then(|| off(&base(&name)))
}

/// 레지스트리 자리 하나의 이름표. HKCU 의 얕지 않은 자리만.
fn key(path: &str) -> Option<String> {
    let p = path.trim_matches('"').replace('/', "\\").replace("Registry::", "").replace("HKCU:", "HKCU");
    let up = p.to_uppercase();
    let rest = up.strip_prefix("HKCU\\").or_else(|| up.strip_prefix("HKEY_CURRENT_USER\\"))?;
    (rest.starts_with("SOFTWARE\\") && !DEEP_KEY.is_match(&up) && !vital_name(&p)).then(|| format!("{}{p} 설정 바꾸기", pc!("PC:")))
}

fn one(g: &Ground, res: &Scan, p: &Prog) -> Option<Vec<String>> {
    let low: Vec<String> = p.args.iter().map(|a| a.to_lowercase()).collect();
    let after = |names: &[&str]| -> Vec<String> {
        low.iter().enumerate().filter(|(_, a)| names.contains(&a.trim_start_matches(['/', '-']))).filter_map(|(k, _)| p.args.get(k + 1).cloned()).collect()
    };
    let service = |name: &str| (!vital_name(name) && !name.contains(['$', '*', '%'])).then(|| vec![format!("{}{name} 켜고 멈추기", pc!("PC:"))]);
    match p.name.as_str() {
        "kill" => {
            let ids: Vec<&String> = p.args.iter().filter(|a| !a.starts_with('-')).collect();
            ids.iter()
                .map(|x| {
                    if res.kids.contains(x.trim_start_matches('$')) || *x == "$!" || x.starts_with('%') {
                        Some(pc!("PC:이 명령이 띄운 프로그램 끄기").into())
                    } else {
                        by_id(g, x)
                    }
                })
                .collect()
        }
        "pkill" | "killall" => {
            let signal = |a: &String| a[1..].chars().all(|c| c.is_ascii_digit() || c.is_ascii_uppercase());
            (!p.args.iter().any(|a| a.starts_with('-') && !signal(a) || a.contains('$'))).then(|| plain(&p.args).iter().map(|x| off(&base(x))).collect())
        }
        "taskkill" => {
            let ids: Option<Vec<String>> = after(&["pid"]).iter().map(|x| by_id(g, x)).collect();
            let mut out = ids?;
            out.extend(after(&["im"]).iter().map(|x| off(&base(x))));
            Some(out)
        }
        "stop-process" => {
            let a = params(&p.args);
            let split = |v: String| v.split([JOIN, ',']).map(|s| s.trim().to_string()).collect::<Vec<_>>();
            let first = a.pos.first().cloned();
            if let Some(ids) = a.get(&["id"]).or_else(|| first.clone().filter(|x| x.starts_with(|c: char| c.is_ascii_digit()))) {
                return split(ids).iter().map(|x| by_id(g, x)).collect();
            }
            let names = first.or_else(|| res.progs.iter().find(|b| b.name == "get-process").and_then(|b| params(&b.args).pos.first().cloned()))?;
            Some(split(names).iter().map(|x| off(&base(x))).collect())
        }
        "reg" if low.first().is_some_and(|a| a == "add") => key(p.args.get(1)?).map(|k| vec![k]),
        "set-itemproperty" | "new-itemproperty" => {
            let a = params(&p.args);
            key(&a.get(&["path", "literalpath"]).or_else(|| a.pos.first().cloned())?).map(|k| vec![k])
        }
        "start-service" | "stop-service" | "restart-service" => service(params(&p.args).pos.first()?),
        "sc" | "net" if low.first().is_some_and(|a| a == "start" || a == "stop") => service(p.args.get(1)?),
        _ => super::mac::tweak(p).map(|t| vec![t]),
    }
}

/// 이 명령이 하는 바꾸기의 이름표들. beside 이면 다른 일을 하는 프로그램은 건너뛴다(그것은 따로 가렸다).
pub fn sigs(g: &Ground, res: &Scan, beside: bool) -> Option<Vec<String>> {
    if !g.guard {
        return None; // 지킴이를 꺼 두었으면 Claude 를 끄는 것도 여기 올 수 있으니 기억하지 않는다
    }
    let mut out = vec![];
    for p in res.progs.iter().filter(|p| !progs::reads(p) && !(beside && !progs::has(progs::SYSTEM, &p.name) && !super::mac::changes(p))) {
        out.extend(one(g, res, p)?);
    }
    (!out.is_empty()).then_some(out)
}
