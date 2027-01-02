//! 이은 Google 계정과, 그 계정들이 함께 쓰는 "데스크톱 앱" 등록. 모두 자격 증명 보관소에만 있고 자료 폴더에는 적지 않는다.
use super::net::Trouble;
use crate::os;
use crate::prelude::*;
use crate::threads::text::rx;
use serde::{Deserialize, Serialize};

const ACCOUNTS: &str = "plop.direct.google.v2";
const DESKTOP: &str = "plop.direct.desktop.v1";
pub const MOST: usize = 8;
const LABEL: usize = 20;
/// plop 을 짓는 사람이 자기 Google Cloud 앱을 넣어 두면 쓰는 사람은 등록 없이 바로 로그인한다. 저장소에는 두지 않는다.
const BUILT_IN: (Option<&str>, Option<&str>) = (option_env!("PLOP_GOOGLE_CLIENT_ID"), option_env!("PLOP_GOOGLE_CLIENT_SECRET"));

/// (기능, 허락받을 범위, 화면 이름). 보내기와 올리기만 하고, 받은편지함과 다른 파일은 읽지 않는다.
pub const SERVICES: [(&str, &str, &str); 2] =
    [("mail", "https://www.googleapis.com/auth/gmail.send", "Gmail"), ("drive", "https://www.googleapis.com/auth/drive.file", "Drive")];
pub const EMAIL: &str = "https://www.googleapis.com/auth/userinfo.email";

rx!(CLIENT_ID, r"^[a-zA-Z0-9_-]{6,160}\.apps\.googleusercontent\.com$");
rx!(CLIENT_KEY, r"^[\x21-\x7e]{6,256}$");
// 눈에 보이지 않거나 글의 방향을 뒤집는 글자
rx!(HIDDEN, r"[\x00-\x1f\x7f-\x{9f}\x{200b}-\x{200f}\x{2028}-\x{202e}\x{2066}-\x{2069}]");

/// 보이는 글자뿐인가. 카드에 보인 것과 나가는 것이 다르지 않게.
pub fn visible(t: &str) -> bool {
    !HIDDEN.is_match(t)
}

pub fn scope(service: &str) -> &'static str {
    SERVICES.iter().find(|(k, _, _)| *k == service).map_or("", |(_, s, _)| s)
}

/// Google Cloud 에서 만든 앱.
#[derive(Clone, PartialEq)]
pub struct Client {
    pub id: String,
    pub secret: String,
}

#[derive(Clone, Serialize, Deserialize)]
pub struct Account {
    /// 이 계정을 이을 때 쓴 앱. 새로 고칠 때도 같은 앱이어야 한다
    pub id: String,
    pub secret: String,
    pub email: String,
    pub uid: String,
    pub refresh: String,
    pub services: Vec<String>,
    /// 이은 번. 다시 이으면 바뀌어, 허락받은 뒤 계정이 바뀐 것을 안다
    pub grant: String,
    pub label: String,
}

impl Account {
    pub fn has(&self, service: &str) -> bool {
        self.services.iter().any(|s| s == service)
    }

    /// "학교 me@school.example"
    pub fn brief(&self) -> String {
        format!("{} {}", self.label, self.email).trim().into()
    }
}

#[derive(Serialize, Deserialize)]
pub struct Book {
    version: u8,
    /// 기본 계정의 uid
    pub default: String,
    pub accounts: Vec<Account>,
}

pub fn label(v: &Value) -> Result<String, Trouble> {
    let l = st(v).trim().to_string();
    if l.chars().count() > LABEL || !visible(&l) {
        return Err(Trouble::new("별칭은 20자 안으로 적어 주세요."));
    }
    Ok(l)
}

/// 화면이 준 JSON 파일에서 앱의 두 값만 꺼낸다. 파일에 적힌 주소들은 믿지 않는다.
pub fn client_of(doc: &Value) -> Result<Client, Trouble> {
    let inside = &doc["installed"];
    if !inside.is_object() {
        return Err(Trouble::new("Google Cloud에서 데스크톱 앱 유형의 OAuth JSON을 선택하세요."));
    }
    let app = Client { id: st(&inside["client_id"]).into(), secret: st(&inside["client_secret"]).into() };
    if !CLIENT_ID.is_match(&app.id) || !CLIENT_KEY.is_match(&app.secret) {
        return Err(Trouble::new("데스크톱 앱의 클라이언트 ID 또는 비밀번호가 올바르지 않아요."));
    }
    Ok(app)
}

/// 이 PC 에 등록한 앱.
pub fn own_client() -> Result<Option<Client>, Trouble> {
    let Some(raw) = os::secret_get(DESKTOP) else { return Ok(None) };
    let doc: Value = serde_json::from_slice(&raw).unwrap_or_default();
    client_of(&doc).map(Some).map_err(|_| Trouble::new(pc!("자격 증명 관리자에 둔 데스크톱 앱 등록 정보를 확인할 수 없어요. 등록을 지우고 다시 등록하세요.")))
}

fn built_in() -> Option<Client> {
    let app = Client { id: BUILT_IN.0?.into(), secret: BUILT_IN.1?.into() };
    CLIENT_ID.is_match(&app.id).then_some(app)
}

/// 로그인에 쓸 앱: 이 PC 에 등록한 것, 없으면 plop 에 들어 있는 것.
pub fn client() -> Result<Option<Client>, Trouble> {
    Ok(own_client()?.or_else(built_in))
}

pub fn put_client(app: &Client) -> Result<(), Trouble> {
    let doc = json!({"installed": {"client_id": app.id, "client_secret": app.secret}});
    os::secret_set(DESKTOP, doc.to_string().as_bytes()).map_err(|_| Trouble::new(pc!("데스크톱 앱을 자격 증명 관리자에 등록하지 못했어요.")))
}

pub fn drop_client() -> bool {
    os::secret_del(DESKTOP)
}

impl Book {
    pub fn load() -> Result<Book, Trouble> {
        let Some(raw) = os::secret_get(ACCOUNTS) else { return Ok(Book { version: 2, default: String::new(), accounts: vec![] }) };
        let broken = || Trouble::new("저장된 Google 연결 정보를 확인할 수 없어요. 다시 연결하세요.");
        let mut book: Book = serde_json::from_slice(&raw).map_err(|_| broken())?;
        if book.version != 2 {
            return Err(broken());
        }
        book.settle();
        Ok(book)
    }

    pub fn save(&mut self) -> Result<(), Trouble> {
        self.settle();
        if self.accounts.is_empty() {
            os::secret_del(ACCOUNTS);
            return Ok(());
        }
        let raw = serde_json::to_vec(self).map_err(|_| Trouble::new("Google 연결 정보를 저장하지 못했어요."))?;
        os::secret_set(ACCOUNTS, &raw).map_err(|_| Trouble::new(pc!("자격 증명 관리자에 Google 연결 정보를 저장하지 못했어요.")))
    }

    /// 기본 계정이 사라졌으면 맨 앞의 것이 기본이 된다.
    fn settle(&mut self) {
        if !self.accounts.iter().any(|a| a.uid == self.default) {
            self.default = self.accounts.first().map(|a| a.uid.clone()).unwrap_or_default();
        }
    }

    /// uid 로 하나. 비었는데 계정이 하나뿐이면 그것.
    pub fn one(&mut self, uid: &str) -> Result<&mut Account, Trouble> {
        let only = self.accounts.len() == 1 && uid.is_empty();
        self.accounts.iter_mut().find(|a| only || a.uid == uid).ok_or(Trouble::new("해당 Google 계정을 찾을 수 없어요. 화면을 다시 확인하세요."))
    }

    /// 이 기능을 켠 계정. who 는 사용자가 말한 별칭이나 주소.
    pub fn pick(&self, service: &str, who: &str) -> Result<&Account, Trouble> {
        let rows: Vec<&Account> = self.accounts.iter().filter(|a| a.has(service)).collect();
        let names = || rows.iter().map(|a| a.brief()).collect::<Vec<_>>().join(", ");
        if rows.is_empty() {
            return Err(Trouble::new(pc!("PC의 plop 설정에서 해당 Google 서비스를 연결해 주세요.")));
        }
        let who = who.trim().to_lowercase();
        if !who.is_empty() {
            let hits: Vec<&&Account> = rows.iter().filter(|a| [&a.uid, &a.email.to_lowercase(), &a.label.to_lowercase()].contains(&&who)).collect();
            return match hits[..] {
                [one] => Ok(one),
                _ => Err(Trouble::new(format!("그 Google 계정이 없거나 이 기능을 켜지 않았어요. 연결된 계정: {}", names()))),
            };
        }
        let main = rows.iter().find(|a| a.uid == self.default).or(if rows.len() == 1 { rows.first() } else { None });
        main.copied().ok_or_else(|| Trouble::new(format!("어느 Google 계정으로 할지 정해 주세요: {}", names())))
    }
}
