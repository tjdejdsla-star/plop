//! Google 에 보내는 요청. 넘기는 답(redirect)을 따라가지 않아 인증이 다른 곳으로 가지 않고, 화면에는 정해 둔 말만 준다.
//! 받은 오류 글에는 주소나 토큰 조각이 섞일 수 있어 화면에도 기록에도 옮기지 않는다.
use crate::outside;
use crate::prelude::*;
use std::time::Duration;

const QUIET: Duration = Duration::from_secs(35);
const MOST: u64 = 1024 * 1024;
const UNSURE: &str = "전송 결과가 불확실해요. 같은 요청을 반복하지 말고 Google에서 확인해 주세요.";

/// 하지 못한 까닭. say 는 화면에 그대로 보여도 된다.
#[derive(Debug, Default)]
pub struct Trouble {
    pub say: String,
    /// Google 이 준 오류의 이름(invalid_grant …)이나 우리가 붙인 이름. 기록에는 이것만 남긴다
    pub kind: String,
    /// 보냈는지 알 수 없다
    pub unsure: bool,
}

impl Trouble {
    pub fn new(say: impl Into<String>) -> Trouble {
        Trouble { say: say.into(), ..Trouble::default() }
    }

    pub fn of(kind: &str, say: impl Into<String>) -> Trouble {
        Trouble { say: say.into(), kind: kind.into(), unsure: false }
    }

    pub fn unsure(say: impl Into<String>) -> Trouble {
        Trouble { say: say.into(), unsure: true, ..Trouble::default() }
    }
}

/// Google 의 주소. 시험에서는 가짜 서버를 가리킨다.
#[derive(Clone)]
pub struct Places {
    pub auth: String,
    pub token: String,
    pub revoke: String,
    pub who: String,
    pub mail: String,
    pub drive: String,
}

impl Default for Places {
    fn default() -> Places {
        // 눌러 보는 점검이 가짜 Google 을 두는 문. 번호만 받아 이 컴퓨터 밖으로는 돌릴 수 없고, 로그인 화면은 늘 진짜 주소다
        let stand_in = std::env::var("PLOP_FAKE_GOOGLE").ok().and_then(|p| p.parse::<u16>().ok());
        let real = Places::real();
        match stand_in {
            Some(port) => Places { auth: real.auth, ..Places::at(&format!("http://127.0.0.1:{port}")) },
            None => real,
        }
    }
}

impl Places {
    fn real() -> Places {
        Places {
            auth: "https://accounts.google.com/o/oauth2/v2/auth".into(),
            token: "https://oauth2.googleapis.com/token".into(),
            revoke: "https://oauth2.googleapis.com/revoke".into(),
            who: "https://www.googleapis.com/oauth2/v2/userinfo".into(),
            mail: "https://gmail.googleapis.com/gmail/v1/users/me/messages/send".into(),
            drive: "https://www.googleapis.com/upload/drive/v3/files?uploadType=multipart&fields=id,name,size,sha256Checksum".into(),
        }
    }

    pub fn at(base: &str) -> Places {
        let to = |p: &str| format!("{base}{p}");
        Places { auth: to("/auth"), token: to("/token"), revoke: to("/revoke"), who: to("/who"), mail: to("/mail"), drive: to("/drive") }
    }
}

/// 답의 번호와 몸. 닿지 못했으면 None.
fn reach(url: &str, bearer: Option<&str>, send: Option<(&str, &[u8])>) -> Option<(u16, Vec<u8>)> {
    let agent = outside::agent(0, QUIET);
    let sign = bearer.map(|t| format!("Bearer {t}"));
    let got = match send {
        Some((ctype, data)) => {
            let ask = agent.post(url).header("Accept", "application/json").header("Content-Type", ctype);
            match &sign {
                Some(s) => ask.header("Authorization", s).send(data),
                None => ask.send(data),
            }
        }
        None => {
            let ask = agent.get(url).header("Accept", "application/json");
            match &sign {
                Some(s) => ask.header("Authorization", s).call(),
                None => ask.call(),
            }
        }
    };
    let mut got = got.ok()?;
    let body = got.body_mut().with_config().limit(MOST).read_to_vec().ok()?;
    Some((got.status().as_u16(), body))
}

/// OAuth 오류의 이름만. 덧붙은 설명은 버린다.
pub fn code(v: &Value) -> String {
    let s = st(v);
    let plain = !s.is_empty() && s.len() <= 40 && s.bytes().all(|b| b.is_ascii_lowercase() || b == b'_');
    if plain {
        s.into()
    } else {
        String::new()
    }
}

/// 토큰을 받거나 새로 고친다.
pub fn token(p: &Places, form: &[(&str, &str)]) -> Result<Value, Trouble> {
    let body: String = form.iter().map(|(k, v)| format!("{k}={}", url_part(v))).collect::<Vec<_>>().join("&");
    let got = reach(&p.token, None, Some(("application/x-www-form-urlencoded", body.as_bytes())));
    let Some((status, body)) = got else { return Err(Trouble::new("Google 연결을 확인해 주세요. 인증을 완료하지 못했어요.")) };
    let v: Value = serde_json::from_slice(&body).unwrap_or_default();
    match status {
        200 if v.is_object() => Ok(v),
        400 | 401 => Err(Trouble::of(&code(&v["error"]), pc!("Google 인증이 만료됐거나 앱 정보가 달라요. PC에서 다시 연결하세요."))),
        _ => Err(refused(status)),
    }
}

/// 연결을 거둔다. 이미 거둔 것이면 된 것으로 친다.
pub fn revoke(p: &Places, token: &str) -> Result<(), Trouble> {
    let body = format!("token={}", url_part(token));
    match reach(&p.revoke, None, Some(("application/x-www-form-urlencoded", body.as_bytes()))) {
        Some((200, _)) => Ok(()),
        Some((400, b)) if serde_json::from_slice::<Value>(&b).is_ok_and(|v| v["error"] == "invalid_token") => Ok(()),
        Some((status, _)) => Err(refused(status)),
        None => Err(Trouble::new("Google 연결을 확인해 주세요. 해제하지 못했어요.")),
    }
}

pub fn who(p: &Places, access: &str) -> Result<Value, Trouble> {
    match reach(&p.who, Some(access), None) {
        Some((200, b)) => Ok(serde_json::from_slice(&b).unwrap_or_default()),
        Some((status, _)) => Err(refused(status)),
        None => Err(Trouble::new("Google 연결을 확인해 주세요. 인증을 완료하지 못했어요.")),
    }
}

/// 메일을 보내거나 파일을 올린다. 한 번만 하고, 됐는지 모르면 모른다고 한다.
pub fn write(url: &str, access: &str, ctype: &str, data: &[u8]) -> Result<Value, Trouble> {
    match reach(url, Some(access), Some((ctype, data))) {
        Some((200..=299, b)) => serde_json::from_slice::<Value>(&b).ok().filter(Value::is_object).ok_or(Trouble::unsure(UNSURE)),
        Some((408 | 500.., _)) | None => Err(Trouble::unsure(UNSURE)),
        Some((status, _)) => Err(refused(status)),
    }
}

fn refused(status: u16) -> Trouble {
    Trouble::of(
        &format!("http_{status}"),
        match status {
            401 => pc!("PC에서 Google 계정을 다시 연결하세요.").into(),
            403 => "Google이 요청을 거절했어요. API 사용 설정과 계정의 권한을 확인하세요.".into(),
            404 => "선택한 폴더를 찾을 수 없거나 plop 에 접근 권한이 없어요.".into(),
            429 => "Google 사용 한도에 도달했어요. 잠시 후 확인하세요.".into(),
            _ => format!("Google이 요청을 처리하지 못했어요. HTTP {status}"),
        },
    )
}
