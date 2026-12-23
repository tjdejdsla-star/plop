//! 가짜 인터넷. 메모에 적은 링크를 plop 이 읽으러 가면 여기로 온다. 어느 주소든 지어낸 글 한 쪽을 준다.
use std::io::{BufRead, BufReader, Write};
use std::net::{TcpListener, TcpStream};

/// 문을 열고 자리("127.0.0.1:1234")를 준다.
pub fn open(ko: bool) -> Result<String, String> {
    let door = TcpListener::bind("127.0.0.1:0").map_err(|e| e.to_string())?;
    let at = door.local_addr().map_err(|e| e.to_string())?.to_string();
    std::thread::spawn(move || {
        for c in door.incoming().flatten() {
            std::thread::spawn(move || answer(c, ko));
        }
    });
    Ok(at)
}

fn answer(mut c: TcpStream, ko: bool) -> Option<()> {
    let mut lines = BufReader::new(c.try_clone().ok()?).lines();
    let path = lines.next()?.ok()?.split(' ').nth(1)?.to_string();
    let host = lines
        .map_while(Result::ok)
        .take_while(|l| !l.is_empty())
        .find_map(|l| l.to_lowercase().strip_prefix("host:").map(|h| h.trim().to_string()))
        .unwrap_or_default();
    let last = path.trim_matches('/').rsplit('/').next().unwrap_or("").replace(['-', '_'], " ");
    let name = if last.is_empty() { host.clone() } else { last };
    let (about, text) = if ko {
        (
            "작게 시작해서 오래 이어 가는 법",
            "처음부터 다 갖추지 않아도 돼요. 자주 쓰는 하나를 먼저 고치고, 일주일 뒤에 무엇이 달라졌는지 적어 봐요. 적은 것이 다음에 고칠 것을 알려 줘요.",
        )
    } else {
        ("Start small, keep it going", "You do not need everything at once. Fix the one thing you use most, and a week later write down what changed. That note tells you what to fix next.")
    };
    let page = format!("<!doctype html><meta charset=utf-8><title>{name}</title><meta property=\"og:title\" content=\"{name}\"><meta property=\"og:description\" content=\"{about}\"><meta property=\"og:site_name\" content=\"{host}\"><article><h1>{name}</h1><p>{text}</p><p>{text}</p></article>");
    write!(c, "HTTP/1.1 200 OK\r\nContent-Type: text/html; charset=utf-8\r\nContent-Length: {}\r\nConnection: close\r\n\r\n{page}", page.len()).ok()
}
