//! 누가 언제 이었는지 남기는 기록(data/link/log.jsonl). 다시 켜도 볼 수 있다.
use crate::prelude::*;
use parking_lot::Mutex;
use std::io::Write;
use std::path::PathBuf;

const KEEP: usize = 500;
/// 화면에 쓰려고 메모리에 두는 줄 수.
const RECENT: usize = 20;

pub struct Journal {
    file: PathBuf,
    recent: Mutex<Vec<Value>>,
}

impl Journal {
    pub fn open(file: PathBuf) -> Journal {
        let text = std::fs::read_to_string(&file).unwrap_or_default();
        let lines: Vec<&str> = text.lines().filter(|l| !l.trim().is_empty()).collect();
        if lines.len() > KEEP {
            let kept = lines[lines.len() - KEEP..].join("\n") + "\n";
            let _ = write_file(&file, kept.as_bytes()); // 못 줄여도 다음에 켤 때 다시 줄인다
        }
        let recent = lines[lines.len().saturating_sub(RECENT)..].iter().map(|l| parse(l)).filter(Value::is_object).collect();
        Journal { file, recent: Mutex::new(recent) }
    }

    pub fn note(&self, text: &str, name: &str) {
        let mut line = json!({"at": now() as i64, "text": text});
        if !name.is_empty() {
            line["name"] = head(name, 60).into();
        }
        note!("폰 연결: {text}");
        let mut recent = self.recent.lock();
        let kept = self.file.parent().map_or(Ok(()), std::fs::create_dir_all);
        let wrote = kept.and_then(|_| std::fs::OpenOptions::new().create(true).append(true).open(&self.file)).and_then(|mut f| writeln!(f, "{line}"));
        if let Err(e) = wrote {
            note!("폰 연결 기록을 적지 못했어요: {e}");
        }
        recent.push(line);
        let extra = recent.len().saturating_sub(RECENT);
        recent.drain(..extra);
    }

    pub fn last(&self, n: usize) -> Vec<Value> {
        let r = self.recent.lock();
        r[r.len().saturating_sub(n)..].to_vec()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_last_lines_are_there_after_a_restart() {
        let file = std::env::temp_dir().join(format!("plop-journal-{}/log.jsonl", token(8)));
        let j = Journal::open(file.clone());
        (0..30).for_each(|i| j.note(&format!("일 {i}"), if i == 29 { "내 폰" } else { "" }));
        let again = Journal::open(file).last(8);
        assert_eq!(again.len(), 8);
        assert_eq!((st(&again[7]["text"]), st(&again[7]["name"])), ("일 29", "내 폰"));
        assert_eq!(again, j.last(8));
    }
}
