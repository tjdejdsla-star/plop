//! 실행 파일에 담긴 화면·지시문·사전을 내준다(build.rs 가 담은 것).
use crate::app::A;
use crate::http::*;
use crate::util::*;
use axum::body::Bytes;
use flate2::read::GzDecoder;
use std::collections::HashMap;
use std::io::{Read, Write};
use std::sync::{LazyLock, Mutex};

pub struct Asset {
    pub name: &'static str,
    /// gzip 으로 줄여 담았나
    pub gz: bool,
    pub data: &'static [u8],
}

include!(concat!(env!("OUT_DIR"), "/assets.rs"));

pub fn find(name: &str) -> Option<&'static Asset> {
    ASSETS.iter().find(|a| a.name == name)
}

/// 담긴 글 하나(지시문, 분배표, 사전 …).
pub fn text(name: &str) -> Option<String> {
    let a = find(name)?;
    let mut s = String::new();
    if a.gz {
        GzDecoder::new(a.data).read_to_string(&mut s).ok()?;
    } else {
        s.push_str(std::str::from_utf8(a.data).ok()?);
    }
    Some(s)
}

pub fn ctype(name: &str) -> &'static str {
    match name.rsplit('.').next().unwrap_or("").to_lowercase().as_str() {
        "html" => "text/html; charset=utf-8",
        "js" => "text/javascript; charset=utf-8",
        "css" => "text/css; charset=utf-8",
        "json" => "application/json; charset=utf-8",
        "txt" => "text/plain; charset=utf-8",
        "svg" => "image/svg+xml",
        "woff2" => "font/woff2",
        "wav" => "audio/wav",
        "png" => "image/png",
        "ico" => "image/x-icon",
        _ => "application/octet-stream",
    }
}

/// 화면 한 장. 받아 둔 것과 같으면 304 로 답한다.
pub fn page(rq: &Rq, name: &str) -> Res {
    let Some(a) = find(name) else { return bad(404, "그 화면을 찾지 못했어요.") };
    static READY: LazyLock<Mutex<HashMap<&'static str, (String, Bytes)>>> = LazyLock::new(Default::default);
    let (etag, body) = READY.lock().unwrap_or_else(|e| e.into_inner()).entry(a.name).or_insert_with(|| ready(a)).clone();
    let seen = rq.header("if-none-match").unwrap_or("");
    if seen.split(',').any(|t| t.trim().trim_start_matches("W/") == etag) {
        return Ok(Reply::Same(etag));
    }
    let mut blob =
        Blob { ctype: ctype(name).into(), body, headers: vec![("etag", etag), ("cache-control", "no-cache".into()), ("vary", "accept-encoding".into())] };
    if rq.header("accept-encoding").unwrap_or("").contains("gzip") {
        blob.headers.push(("content-encoding", "gzip".into()));
    } else {
        let mut plain = vec![];
        GzDecoder::new(&blob.body[..]).read_to_end(&mut plain).map_err(|_| Bad::new(500, "화면 파일을 열지 못했어요."))?;
        blob.body = plain.into();
    }
    Ok(Reply::Bytes(blob))
}

/// 보낼 모양으로 한 번만 차린다. 첫 화면에는 서버 주소(같은 자리)를 알리는 한 줄을 넣는다.
fn ready(a: &Asset) -> (String, Bytes) {
    let mut body = Bytes::from_static(a.data);
    if a.name == "index.html" {
        let html = text(a.name).unwrap_or_default();
        let at = html.find("<head").and_then(|h| html[h..].find('>').map(|e| h + e + 1)).unwrap_or(0);
        let whole = format!("{}<script>window.PLOP_API=\"\"</script>{}", &html[..at], &html[at..]);
        let mut e = flate2::write::GzEncoder::new(Vec::new(), flate2::Compression::new(6));
        if e.write_all(whole.as_bytes()).is_ok() {
            body = e.finish().unwrap_or_default().into();
        }
    }
    (format!("\"{}\"", &sha256_hex(&body)[..16]), body)
}

/// 부르는 주소에 내용이 묶여 있어 바뀌지 않는 것(글꼴, 소리, 첫 화면의 스크립트): 오래 둬도 된다.
fn fixed(name: &str) -> Res {
    let Some(a) = find(name) else { return bad(404, "그 파일을 찾지 못했어요.") };
    let mut headers = vec![("cache-control", "public, max-age=31536000, immutable".to_string())];
    if a.gz {
        headers.push(("content-encoding", "gzip".into()));
    }
    Ok(Reply::Bytes(Blob { ctype: ctype(name).into(), body: Bytes::from_static(a.data), headers }))
}

/// 처음 켠 PC 는 빈 홈을 잠깐 보였다 옮기지 않고 곧바로 처음 안내로 보낸다.
fn index(app: &A, rq: &Rq) -> Res {
    if matches!(rq.from, Peer::Local(_)) && crate::firstrun::waiting(app) {
        return Ok(Reply::Go("/welcome/"));
    }
    page(rq, "index.html")
}

fn welcome(_: &A, rq: &Rq) -> Res {
    let name = match rq.s(0) {
        "" => "index.html",
        n => n,
    };
    page(rq, &format!("welcome/{name}"))
}

pub fn routes(r: &mut Router) {
    r.get("/", index);
    r.get("/index.html", index);
    r.get("/app.js", |_, _| fixed("app.js"));
    r.get("/fonts/{s}", |_, rq| fixed(&format!("fonts/{}", rq.s(0))));
    r.get("/sounds/{s}", |_, rq| fixed(&format!("sounds/{}", rq.s(0))));
    r.get("/welcome/{*}", welcome);
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_screen_is_whole_and_names_this_computer() {
        let (html, app) = (text("index.html").unwrap(), text("app.js").unwrap());
        assert!(html.contains("<script src=\"/app.js?v=") && app.len() > 900_000);
        // 화면은 켜져 있는 컴퓨터의 말만 한다
        let (wrong, locked) = if cfg!(target_os = "macos") {
            (["이 PC", "자격 증명 관리자"], "키는 Mac 키체인에 안전하게 저장하고")
        } else {
            (["이 Mac", "키체인"], "키는 Windows 자격 증명 관리자에 안전하게 저장하고")
        };
        for part in [&html, &app] {
            let part = part.replace("이 Mac(PC)", ""); // 다른 컴퓨터의 단추 이름은 그쪽이 무엇이든 맞게 둘 다 적는다
            for word in wrong.iter().chain([&"/* piece "]) {
                let near = part.find(word).map(|at| part[at..].chars().take(60).collect::<String>());
                assert_eq!(near, None, "{word}");
            }
        }
        assert!(app.contains("/Mac/.test") && app.contains(locked));
        // 지시문의 when= 은 받은 말에서 찾을 낱말이라 그대로여야 한다
        assert!(text("prompts/work.md").unwrap().contains("맥\\s*앱"));
        assert!(text("prompts/talk.md").unwrap().len() > 1000);
        assert!(crate::util::parse(&text("cards.json").unwrap()).is_object());
    }

    /// 사진 아랫줄에서 이어 깐 색이 둥근 위 모서리까지 올라가면 어두운 사진의 모서리가 희끗해진다.
    #[test]
    fn the_colour_under_a_picture_stops_short_of_its_rounded_top() {
        let html = text("index.html").unwrap();
        let painted: Vec<&str> = html.split("background-image:var(--picture-strip);").skip(1).collect();
        assert!(!painted.is_empty());
        for rule in painted {
            let rule = rule.split('}').next().unwrap_or("");
            assert!(rule.contains("background-position:bottom;background-size:100% calc(100% - 24px)"), "{rule}");
        }
    }

    #[test]
    fn a_new_pc_opens_the_guide_until_it_is_finished() {
        let app = crate::engines::test_app();
        let open = |from| index(app, &Rq::new("GET", "/", Default::default(), Bytes::new(), from)).unwrap();
        let here = || Peer::Local("127.0.0.1:1".parse().unwrap());
        assert!(matches!(open(here()), Reply::Go("/welcome/")));
        assert!(matches!(open(Peer::Phone("p".into())), Reply::Bytes(_)));
        app.store.set("firstrun", serde_json::json!({"done_at": 1}));
        assert!(matches!(open(here()), Reply::Bytes(_)));
    }
}
