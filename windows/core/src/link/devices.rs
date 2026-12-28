//! 짝지은 폰 목록(server/link.py 의 devices.json). 알림을 잠그는 열쇠는 여기 적지 않고 자격 증명 관리자에 둔다.
use super::noise;
use crate::prelude::*;
use serde::{Deserialize, Serialize};
use std::path::PathBuf;

pub const MAX: usize = 20;
/// 이만큼 안 쓴 기기는 저절로 끊는다(config link.expire_days, 0 이면 끄기).
const EXPIRE_DAYS: f64 = 180.0;

#[derive(Clone, Default, Debug, Serialize, Deserialize)]
#[serde(default)]
pub struct Device {
    pub id: String,
    /// 폰의 공개 열쇠
    #[serde(rename = "pub")]
    pub key: String,
    pub name: String,
    pub kind: String,
    pub app: String,
    pub lang: String,
    pub added: i64,
    pub seen: i64,
    pub via: String,
    /// 이 컴퓨터의 화면을 보게 둘지. 적지 않았으면 볼 수 있다
    pub screen: Option<bool>,
    #[serde(skip)]
    pub push: Option<Push>,
}

/// 그 폰에 알림을 보내는 데 쓰는 것. 중계가 준 번호와, 폰만 아는 봉투 열쇠.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Push {
    pub id: String,
    pub key: String,
    #[serde(default)]
    pub url: Option<String>,
    /// 직접 보낼 수 있는 개인용 본체만 받는다. 다른 알림 열쇠처럼 열쇠고리에만 둔다.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub direct: Option<crate::push::direct::Address>,
}

impl Push {
    /// 폰이 알려 준 것. 꼴이 다르면 받지 않는다. 주소(url)는 따로 확인한다.
    pub fn read(m: &Map<String, Value>) -> Option<Push> {
        let word = |k: &str| m.get(k).and_then(Value::as_str).unwrap_or("").to_string();
        let (id, key) = (word("push_id"), word("key"));
        let fits = id.len() == 22 && id.bytes().all(|b| b.is_ascii_alphanumeric() || b == b'_' || b == b'-');
        noise::raw32(&key).filter(|_| fits)?;
        let direct = m.get("direct").and_then(crate::push::direct::Address::read);
        Some(Push { id, key, url: Some(head(&word("url"), 200)).filter(|u| !u.is_empty()), direct })
    }
}

impl Device {
    pub fn may_watch(&self) -> bool {
        self.screen != Some(false)
    }

    pub fn expired(&self) -> bool {
        let days = conf::get()["link"]["expire_days"].as_f64().unwrap_or(EXPIRE_DAYS);
        days > 0.0 && now() - self.seen as f64 > days * 86400.0
    }
}

pub struct Devices {
    file: PathBuf,
    /// 자격 증명 관리자 안의 자리
    secret: String,
    pub list: Vec<Device>,
}

impl Devices {
    pub fn load(file: PathBuf, secret: &str) -> Devices {
        let saved = std::fs::read_to_string(&file).map(|s| parse(&s)).unwrap_or(Value::Null);
        let mut list: Vec<Device> = saved["devices"].as_array().into_iter().flatten().filter_map(|d| Device::deserialize(d).ok()).collect();
        list.retain(|d| !d.id.is_empty() && noise::raw32(&d.key).is_some());
        let mut me = Devices { file, secret: format!("{secret}/push"), list };
        for i in 0..me.list.len() {
            let kept = crate::os::secret_get(&me.note_key(&me.list[i].id));
            me.list[i].push = kept.and_then(|b| serde_json::from_slice(&b).ok());
        }
        me
    }

    fn note_key(&self, id: &str) -> String {
        format!("{}/{id}", self.secret)
    }

    pub fn save(&mut self) {
        self.list.sort_by_key(|d| d.added);
        let all = json!({"v": 1, "devices": self.list});
        if let Err(e) = write_file(&self.file, all.to_string().as_bytes()) {
            note!("짝지은 폰 목록을 적지 못했어요: {e}");
        }
    }

    pub fn get(&mut self, id: &str) -> Option<&mut Device> {
        self.list.iter_mut().find(|d| d.id == id)
    }

    pub fn remove(&mut self, id: &str) -> Option<Device> {
        let at = self.list.iter().position(|d| d.id == id)?;
        let gone = self.list.remove(at);
        crate::os::secret_del(&self.note_key(id));
        self.save();
        Some(gone)
    }

    /// 알림 받을 자리를 바꾼다. None 이면 더는 보내지 않는다.
    pub fn set_push(&mut self, id: &str, push: Option<Push>) -> bool {
        let name = self.note_key(id);
        let Some(d) = self.list.iter_mut().find(|d| d.id == id) else { return false };
        if d.push == push {
            return true;
        }
        match &push {
            Some(p) => {
                if let Err(e) = crate::os::secret_set(&name, json!(p).to_string().as_bytes()) {
                    note!("알림 열쇠를 적어 두지 못했어요: {e}");
                    return false;
                }
            }
            None => {
                crate::os::secret_del(&name);
            }
        }
        d.push = push;
        true
    }

    /// 알림을 받을 폰.
    pub fn listening(&self) -> Vec<(String, Push)> {
        self.list.iter().filter(|d| !d.expired()).filter_map(|d| Some((d.id.clone(), d.push.clone()?))).collect()
    }
}
