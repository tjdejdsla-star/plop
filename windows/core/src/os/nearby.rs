//! 같은 Wi-Fi 에 붙이는 이름표(DNS-SD). 놓으면 떼어진다.
use mdns_sd::{IfKind, ServiceDaemon, ServiceInfo};

pub struct Sign {
    daemon: ServiceDaemon,
    name: String,
}

/// kind 는 `_plop._tcp` 처럼 적는다.
pub fn hang(name: &str, kind: &str, port: u16, marks: &[(&str, &str)]) -> Result<Sign, mdns_sd::Error> {
    let host: String = name.chars().map(|c| if c.is_ascii_alphanumeric() { c.to_ascii_lowercase() } else { '-' }).collect();
    let info = ServiceInfo::new(&format!("{kind}.local."), name, &format!("plop-{host}.local."), "", port, marks)?.enable_addr_auto();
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
