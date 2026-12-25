//! 받은 영상의 장면을 뽑고, 무엇을 받았는지 적은 기록을 옆에 둔다. 장면을 뽑는 도구는 지금 Mac 에만 있다.
use super::size;
use crate::os::media;
use crate::util::*;
use std::path::{Path, PathBuf};

const SHOTS: usize = 4;

/// 영상 줄. 장면을 뽑지 못하면 None.
pub fn record(path: &Path) -> Option<String> {
    let stem = path.with_extension("").to_string_lossy().into_owned();
    let got = media::film(path, &PathBuf::from(format!("{stem}-장면")), SHOTS)?;
    let note = PathBuf::from(format!("{stem}-영상기록.md"));
    let shots: Vec<String> = got.shots.iter().map(|p| p.display().to_string()).collect();
    let name = path.file_name().unwrap_or_default().to_string_lossy();
    let bytes = path.metadata().map_or(0, |m| m.len());
    let (at, sec) = (now(), got.seconds as u64);
    let made = got.made.map_or("모름".into(), |t| fmt("%Y-%m-%d %H:%M", t));
    let sound = if got.sound { pc!("있음 (이 PC 는 소리를 듣지 못함)") } else { "없음" };
    let text = [
        "# 받은 영상 기록\n".to_string(),
        format!("- 받은 때: {}", fmt("%Y-%m-%d %H:%M", at)),
        format!("- 재생 파일: {name} ({})", size(bytes)),
        format!("- 길이: {}분 {}초", sec / 60, sec % 60),
        format!("- 화면: {}×{}", got.width, got.height),
        format!("- 찍은 때: {made}"),
        format!("- 소리: {sound}"),
        format!("- 장면:\n{}\n", shots.iter().map(|s| format!("  - {s}")).collect::<Vec<_>>().join("\n")),
        "## 내용\n(비어 있으면 위 장면 그림을 Read 로 보고 판단한다)\n".to_string(),
    ];
    write_file(&note, text.join("\n").as_bytes()).ok()?;
    let how = "장면을 Read 로 보고 무슨 영상인지 판단해 답한다. 파일을 고칠 수 있는 일이면 기록 파일의 '## 내용' 아래에 두세 줄 적는다(못 고치면 그 말은 하지 않는다).";
    Some(format!("- 영상 기록 {}\n  장면 {}장: {}\n  {how}", note.display(), shots.len(), shots.join(", ")))
}
