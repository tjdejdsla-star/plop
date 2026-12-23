//! 같은 Wi-Fi 의 폰이 이 PC 를 찾게 이름표를 붙인다(_plop._tcp). 문이 열려 있는 동안만 둔다.
use super::home;
use crate::prelude::*;
use mdns_sd::{IfKind, ServiceDaemon, ServiceInfo};

const KIND: &str = "_plop._tcp.local.";

pub struct Sign {
    daemon: ServiceDaemon,
    name: String,
}

impl Sign {
    /// 붙이지 못해도 폰은 QR 에 적힌 주소와 중계로 이어지므로 기록만 남긴다.
    pub fn hang(port: u16, room: &str) -> Option<Sign> {
        if conf::get()["link"]["bonjour"] == false {
            return None;
        }
        put(port, room).map_err(|e| note!("Wi-Fi 이름표를 붙이지 못했어요: {e}")).ok()
    }
}

fn put(port: u16, room: &str) -> Result<Sign, mdns_sd::Error> {
    let name = home::pc_name();
    let host: String = name.chars().map(|c| if c.is_ascii_alphanumeric() { c.to_ascii_lowercase() } else { '-' }).collect();
    let marks = [("v", "1"), ("r", &room[..10])];
    let info = ServiceInfo::new(KIND, &name, &format!("plop-{host}.local."), "", port, &marks[..])?.enable_addr_auto();
    let daemon = ServiceDaemon::new()?;
    // 문은 IPv4 로만 연다
    daemon.disable_interface(vec![IfKind::IPv6, IfKind::LoopbackV4])?;
    let name = info.get_fullname().to_string();
    daemon.register(info)?;
    Ok(Sign { daemon, name })
}

impl Drop for Sign {
    fn drop(&mut self) {
        // 이미 멎었으면 할 일이 없다
        let _ = self.daemon.unregister(&self.name);
        let _ = self.daemon.shutdown();
    }
}
