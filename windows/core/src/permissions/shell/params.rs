//! PowerShell 의 매개변수를 이름과 값으로 나눈다.
use super::names::Names;
use super::JOIN;

/// PowerShell 의 매개변수: -이름 값 과 이름 없는 값으로 나눈 것.
#[derive(Default, Debug)]
pub struct Params {
    pub named: Vec<(String, String)>,
    pub pos: Vec<String>,
}

/// 값을 받지 않는 매개변수
const SWITCHES: Names = Names(&[
    "force recurse append nonewline passthru whatif verbose debug noclobber asplaintext usebasicparsing wait nonewwindow raw file",
    "directory hidden readonly system asbytestream container notypeinformation nti includetypeinformation update skipcertificatecheck",
    "disablekeepalive usedefaultcredentials allmatches casesensitive simplematch list quiet notmatch leaf parent resolve literal",
    "fulltype unique descending ascending compress asarray ashashtable s r fo recursive followsymlink name nologo allusers",
    "followrellink exact autosize wrap hidetableheaders loaduserprofile usenewenvironment noenumerate",
]);

impl Params {
    /// 매개변수 이름은 앞 글자만 적어도 통한다: -Dest, -Lit
    pub fn get(&self, names: &[&str]) -> Option<String> {
        self.named.iter().find(|(n, _)| names.iter().any(|f| f == n || n.len() >= 2 && f.starts_with(n.as_str()))).map(|(_, v)| v.clone())
    }
}

pub fn params(args: &[String]) -> Params {
    let mut out = Params::default();
    let mut k = 0;
    while k < args.len() {
        let a = &args[k];
        let dash = a.starts_with(['-', '–', '—']) && a.chars().nth(1).is_some_and(|c| c.is_ascii_alphabetic());
        if !dash {
            out.pos.push(a.clone());
            k += 1;
            continue;
        }
        let body: String = a.chars().skip(1).collect();
        if let Some((n, v)) = body.split_once(':') {
            out.named.push((n.to_lowercase(), v.to_string()));
            if v.is_empty() && k + 1 < args.len() {
                out.named.last_mut().into_iter().for_each(|x| x.1 = args[k + 1].clone());
                k += 1;
            }
            k += 1;
            continue;
        }
        let n = body.to_lowercase();
        let value = args.get(k + 1).filter(|v| !v.starts_with('-') || v.contains(JOIN) || v.parse::<f64>().is_ok());
        match value {
            Some(v) if !SWITCHES.has(&n) => {
                out.named.push((n, v.clone()));
                k += 2;
            }
            _ => {
                out.named.push((n, String::new()));
                k += 1;
            }
        }
    }
    out
}
