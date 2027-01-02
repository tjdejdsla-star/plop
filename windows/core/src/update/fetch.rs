//! 설치 파일을 받아, GitHub 이 알려 준 크기와 확인 값(sha256)에 맞을 때만 남긴다.
use super::release::Found;
use crate::prelude::*;
use crate::{os, outside};
use sha2::{Digest, Sha256};
use std::io::{Read, Write};
use std::path::Path;
use std::time::Duration;

/// 크기를 알려 주지 않는 답을 끝없이 받지 않게.
const MOST: u64 = 500 << 20;
const QUIET: Duration = Duration::from_secs(60);

pub fn releases(api: &str, repo: &str) -> Result<Value, String> {
    let url = format!("{api}/repos/{repo}/releases?per_page=30");
    let mut r = outside::agent(3, Duration::from_secs(20))
        .get(&url)
        .header("Accept", "application/vnd.github+json")
        .call()
        .map_err(|e| outside::why(&e).to_string())?;
    match r.status().as_u16() {
        200 => r.body_mut().read_json::<Value>().map_err(|_| "알 수 없는 답".into()),
        code => Err(code.to_string()),
    }
}

/// 까닭은 화면에 그대로 보인다.
pub fn download(f: &Found, to: &Path) -> Result<(), String> {
    let Some(want) = f.digest.strip_prefix("sha256:") else {
        return Err("릴리스에 파일 확인 값이 없어요".into());
    };
    let part = to.with_extension("part");
    // 받은 것과 지금 판의 사본, 풀어 놓을 자리까지
    if os::disk(to.parent().unwrap_or(to)).is_some_and(|(free, _)| free < f.size * 4) {
        return Err("저장 공간이 부족해요".into());
    }
    let got = receive(f, &part);
    let kept = got.and_then(|(size, sum)| {
        if (f.size > 0 && size != f.size) || !sum.eq_ignore_ascii_case(want) {
            return Err("받은 파일이 릴리스와 달라요".into());
        }
        move_to(&part, to).map_err(|_| "받은 파일을 적지 못했어요".into())
    });
    if kept.is_err() {
        let _ = std::fs::remove_file(&part);
    }
    kept
}

/// 받으면서 센 크기와 sha256.
fn receive(f: &Found, part: &Path) -> Result<(u64, String), String> {
    let lost = |_| "업데이트를 다운로드하다가 연결이 끊겼어요".to_string();
    let r = outside::agent(5, QUIET).get(&f.url).call().map_err(|e| format!("업데이트를 다운로드하지 못했어요({})", outside::why(&e)))?;
    if r.status() != 200 {
        return Err(format!("업데이트를 다운로드하지 못했어요({})", r.status().as_u16()));
    }
    let limit = if f.size > 0 { f.size } else { MOST };
    let mut from = r.into_body().into_with_config().limit(u64::MAX).reader().take(limit + 1);
    let mut file = std::fs::File::create(part).map_err(|_| "받은 파일을 적지 못했어요")?;
    let (mut sum, mut size, mut buf) = (Sha256::new(), 0u64, vec![0u8; 1 << 16]);
    loop {
        let n = from.read(&mut buf).map_err(lost)?;
        if n == 0 {
            break;
        }
        sum.update(&buf[..n]);
        file.write_all(&buf[..n]).map_err(|_| "저장 공간이 부족해요")?;
        size += n as u64;
    }
    file.sync_all().map_err(|_| "받은 파일을 적지 못했어요")?;
    Ok((size, sum.finalize().iter().map(|b| format!("{b:02x}")).collect()))
}
