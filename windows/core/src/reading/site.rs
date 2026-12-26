//! 시험이 쓰는 가짜 웹 서버. 바깥 이름을 모두 이리로 보낸다.
use super::net::Web;
use std::io::{Read, Write};
use std::net::{SocketAddr, TcpListener};
use std::sync::Arc;

const OFF: &str = "/__off";

/// 어느 이름으로 물어도 이 PC 의 빈 포트에서 답하는 서버. 버리면 꺼진다.
pub struct Site(SocketAddr);

impl Site {
    /// say(이름, 길) → 답 그대로의 글자
    pub fn new(say: impl Fn(&str, &str) -> Vec<u8> + Send + Sync + 'static) -> Site {
        let (door, say) = (TcpListener::bind("127.0.0.1:0").unwrap(), Arc::new(say));
        let at = door.local_addr().unwrap();
        std::thread::spawn(move || {
            for c in door.incoming().flatten() {
                let (mut c, say) = (c, say.clone());
                let mut raw = [0; 4096];
                let n = c.read(&mut raw).unwrap_or(0);
                let ask = String::from_utf8_lossy(&raw[..n]).to_string();
                let path = ask.split_whitespace().nth(1).unwrap_or("").to_string();
                if path == OFF {
                    return;
                }
                let host = ask.lines().find_map(|l| l.to_lowercase().strip_prefix("host: ").map(String::from)).unwrap_or_default();
                std::thread::spawn(move || c.write_all(&say(&host, &path)));
            }
        });
        Site(at)
    }

    pub fn web(&self) -> Web {
        Web::to(Some(self.0))
    }
}

impl Drop for Site {
    fn drop(&mut self) {
        if let Ok(mut c) = std::net::TcpStream::connect(self.0) {
            let _ = c.write_all(format!("GET {OFF} HTTP/1.1\r\n\r\n").as_bytes());
        }
    }
}

pub fn answer(status: &str, head: &str, body: &[u8]) -> Vec<u8> {
    let top = format!("HTTP/1.1 {status}\r\n{head}\r\nContent-Length: {}\r\nConnection: close\r\n\r\n", body.len());
    [top.as_bytes(), body].concat()
}

pub fn page(body: &str) -> Vec<u8> {
    answer("200 OK", "Content-Type: text/html; charset=utf-8", body.as_bytes())
}

pub fn go(to: &str) -> Vec<u8> {
    answer("302 Found", &format!("Location: {to}"), b"")
}

pub fn png(side: u32) -> Vec<u8> {
    picture(side, side, 0)
}

/// 한 가지 색(shade)으로 채운 그림
pub fn picture(w: u32, h: u32, shade: u8) -> Vec<u8> {
    let mut out = std::io::Cursor::new(vec![]);
    image::RgbImage::from_pixel(w, h, image::Rgb([shade; 3])).write_to(&mut out, image::ImageFormat::Png).unwrap();
    out.into_inner()
}
