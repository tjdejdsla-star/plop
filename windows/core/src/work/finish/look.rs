//! 결과를 직접 해 본 AI 들의 답을 읽고 모으는 계산(server/finish.py 의 read_look·photos·weigh).
use super::book::{Book, Odd, Seen};
use crate::result::lines;
use crate::threads::text::rx;
use crate::util::*;
use crate::work::handoff::nothing;
use crate::work::trial::{self, Found};
use serde_json::{json, Value};
use std::collections::{BTreeMap, BTreeSet};
use std::path::{Path, PathBuf};

/// 기준을 그대로 옮기지 않았으면 이만큼의 앞머리로 찾는다
const HEAD: usize = 20;
/// 더 좋게 할 것은 많아야 셋
const BETTER: usize = 3;
rx!(NO, r"^\s*(\d+)\s*[.)번:]?\s*(.*)");
rx!(UNFIT, r"^\s*기준이\s*틀림\s*[:：]?\s*");
// "3-빈 장바구니.png", 화면 찍기 도구로 찍은 "플롭-12-후-3-빈 장바구니.jpg"
rx!(SHOT, r"(?i)^(?:플롭-\d+[-\s][전후][-\s])?(\d{1,2})[-_.\s].*?(?:png|jpe?g|webp|gif)$");

/// 이번에 볼 기준들: 번호와 글.
pub struct Asked {
    keys: Vec<String>,
    no: BTreeMap<usize, String>,
    text: BTreeMap<String, String>,
}

impl Asked {
    pub fn new(b: &Book, keys: &[String]) -> Asked {
        let no = b.numbers().into_iter().filter(|(_, k)| keys.contains(k)).collect();
        let head_of = |k: &String| Some((head(&one_line(b.text.get(k)?), HEAD), k.clone())).filter(|(t, _)| !t.is_empty());
        Asked { keys: keys.to_vec(), no, text: keys.iter().filter_map(head_of).collect() }
    }

    fn key(&self, row: &str) -> Option<&String> {
        let m = NO.captures(row);
        let by_no = m.as_ref().and_then(|m| self.no.get(&m[1].parse().ok()?));
        by_no.or_else(|| self.text.get(&head(m.as_ref().map_or(row, |m| m.get(2).map_or("", |x| x.as_str())), HEAD)))
    }
}

/// 한 명이 해 본 것.
#[derive(Default, serde::Serialize)]
pub struct Eye {
    /// 이 대화의 이름과 화면에 보일 이름
    pub who: String,
    pub label: String,
    /// 기준 → (pass·fail·unsure·wrong, 해 본 것)
    pub got: BTreeMap<String, (&'static str, String)>,
    pub better: Vec<String>,
    /// 돌려 본 것들
    pub ran: Vec<String>,
    /// 기준 → 찍은 사진
    pub pics: BTreeMap<String, PathBuf>,
}

impl Eye {
    /// 중간에 본 것은 정식 집계 전까지만 보관한다. 실행 기록은 합산 기록과 같은 길이로 한정한다.
    pub fn receipt(&self) -> Option<Value> {
        if self.ran.is_empty() || self.who.is_empty() || self.label.is_empty() {
            return None;
        }
        let mut eye = serde_json::to_value(self).ok()?;
        eye["ran"] = json!(self.ran[self.ran.len().saturating_sub(12)..]);
        (eye.to_string().len() <= 48 * 1024).then_some(eye)
    }

    /// 슬롯의 판정 근거가 온전히 남았을 때만 같은 단계에서 이어 쓴다.
    pub fn restore(v: &Value, asked: &Asked) -> Option<Self> {
        let mut eye = Self {
            who: v["who"].as_str()?.into(),
            label: v["label"].as_str()?.into(),
            better: serde_json::from_value(v["better"].clone()).ok()?,
            ran: serde_json::from_value(v["ran"].clone()).ok()?,
            pics: serde_json::from_value(v["pics"].clone()).ok()?,
            ..Self::default()
        };
        if eye.ran.is_empty() || eye.who.is_empty() || eye.label.is_empty() || eye.pics.values().any(|p| !p.is_file()) {
            return None;
        }
        for (k, row) in v["got"].as_object()? {
            let result = match row[0].as_str()? {
                "pass" => "pass",
                "fail" => "fail",
                "unsure" => "unsure",
                "wrong" => "wrong",
                _ => return None,
            };
            eye.got.insert(k.clone(), (result, row[1].as_str()?.to_string()));
        }
        asked.keys.iter().all(|k| eye.got.contains_key(k)).then_some(eye)
    }
}

/// 답을 읽는다. 실제로 해 본 것(ran)이 없으면 통과로 치지 않는다.
pub fn read(text: &str, asked: &Asked, ran: Vec<String>) -> Eye {
    let mut eye = Eye { ran, ..Eye::default() };
    for row in trial::read(text, &[]).checks {
        let mut how = row.how;
        let mut r = match row.found {
            Found::Pass => "pass",
            Found::Bad => "fail",
            Found::Unsure if UNFIT.is_match(&how) => "wrong",
            Found::Unsure => "unsure",
        };
        if r == "pass" && eye.ran.is_empty() {
            (r, how) = ("unsure", "직접 해 본 기록이 없어요.".into());
        }
        let k = match asked.key(&row.what) {
            Some(k) => k.clone(),
            None if r != "fail" => continue,
            None => {
                how = format!("{}: {how}", row.what); // 기준에는 없지만 돌리다 드러난 고장
                "0".into()
            }
        };
        if eye.got.get(&k).is_none_or(|g| g.0 != "fail") {
            eye.got.insert(k, (r, head(&how, 800)));
        }
    }
    eye.better =
        lines::all(text, "더 좋게").iter().map(|l| head(l.trim(), 200)).filter(|l| !l.is_empty() && !nothing(l) && !l.starts_with("없")).take(BETTER).collect();
    eye
}

/// 확인하며 찍은 사진들. 이름은 그 기준의 번호로 시작한다(prompts/finish.md 의 look). 같은 번호면 마지막에 찍은 것.
pub fn photos(at: &Path, asked: &Asked) -> BTreeMap<String, PathBuf> {
    let mut shots: Vec<_> =
        std::fs::read_dir(at).into_iter().flatten().flatten().filter_map(|e| Some((e.metadata().ok()?.modified().ok()?, e.path()))).collect();
    shots.sort();
    let of = |p: &PathBuf| asked.no.get(&SHOT.captures(&nfc(&p.file_name()?.to_string_lossy()))?[1].parse().ok()?).cloned();
    shots.into_iter().filter_map(|(_, p)| Some((of(&p)?, p))).collect()
}

/// 본 AI 들의 판정을 모은다. odd 는 앞서 판정이 갈려 이번 한 명이 가르는 기준, words 는 하신 말씀인 기준.
/// 통과와 안 됨이 갈리면 아직 정하지 않고 다른 AI 가 한 번 더 본다.
pub fn weigh(eyes: &[Eye], asked: &Asked, odd: &BTreeMap<String, Odd>, words: &BTreeSet<String>) -> Value {
    let (mut got, mut by, mut why, mut split) = (json!({}), json!({}), json!({}), json!({}));
    let more: BTreeSet<&String> = eyes.iter().flat_map(|e| e.got.keys()).filter(|k| !asked.keys.contains(k)).collect();
    for k in asked.keys.iter().chain(more) {
        let missing = ("unsure", "판정이 빠졌어요.".to_string());
        let saw: Vec<(&Eye, &str, String)> = eyes.iter().map(|e| (e, e.got.get(k).unwrap_or(&missing).clone())).map(|(e, (r, how))| (e, r, how)).collect();
        let of = |r: &str| saw.iter().filter(|s| s.1 == r).collect::<Vec<_>>();
        let (ok, bad, unfit) = (of("pass"), of("fail"), of("wrong"));
        if !asked.keys.contains(k) && bad.is_empty() {
            continue;
        }
        let pick = [&bad, &ok, &unfit].into_iter().find(|p| !p.is_empty()).cloned().unwrap_or_else(|| saw.iter().collect());
        let Some((_, r, how)) = pick.first() else { continue };
        let (mut r, mut how) = (*r, how.clone());
        if r == "wrong" && words.contains(k) {
            // 하신 말씀이 틀렸다고는 하지 못한다: 까닭만 남기고 볼 길이 없는 것으로
            (r, how) = ("unsure", UNFIT.replace(&how, "").into_owned());
        }
        let names = |rows: &[&(&Eye, &str, String)]| rows.iter().map(|s| s.0.who.clone()).collect::<Vec<_>>();
        let tied = !ok.is_empty() && !bad.is_empty() && !odd.contains_key(k);
        let mut who: Vec<String> = vec![];
        pick.iter().map(|s| &s.0.label).for_each(|l| who.extend((!who.contains(l)).then(|| l.clone())));
        let shot = pick.iter().find_map(|s| s.0.pics.get(k)).map(|p| p.to_string_lossy().into_owned()).unwrap_or_default();
        why[k] = json!(Seen { r: if tied { "odd" } else { r }.into(), how: how.clone(), who, shot });
        if tied {
            split[k] = json!(Odd { how, ok: names(&ok) });
            continue;
        }
        got[k] = json!(r);
        if r == "pass" {
            by[k] = json!([names(&ok), odd.get(k).map(|o| o.ok.clone()).unwrap_or_default()].concat());
        } else if r == "unsure" {
            // 두 대화가 실제로 시도하고 같은 기준에 확인 불가라고 답했나.
            // 빈 답, 빠진 항목, 시도 없이 통과라고 한 답은 두 번째 시도로 세지 않는다.
            let tried =
                eyes.iter().filter(|e| !e.ran.is_empty() && !e.who.is_empty() && e.got.get(k).is_some_and(|(r, how)| *r == "unsure" && !how.trim().is_empty()));
            by[k] = json!(tried.map(|e| &e.who).collect::<BTreeSet<_>>());
        }
    }
    json!({"got": got, "eyes": by, "why": why, "odd": split})
}

#[cfg(test)]
mod tests {
    use super::*;

    fn asked() -> Asked {
        let row = |n: usize, k: &str| (n, k.to_string());
        let keys = ["0", "1", "2"].map(String::from).to_vec();
        Asked {
            keys,
            no: [row(1, "0"), row(2, "1"), row(3, "2")].into(),
            text: [("저장하면 목록에 남아요".into(), "1".into()), ("글이 잘리지 않아요".into(), "2".into())].into(),
        }
    }

    fn eye(who: &str, got: &[(&str, &'static str, &str)]) -> Eye {
        let got = got.iter().map(|(k, r, how)| (k.to_string(), (*r, how.to_string()))).collect();
        Eye { who: format!("{who}/1"), label: who.into(), got, ..Eye::default() }
    }

    #[test]
    fn rows_are_matched_by_number_or_by_words() {
        let said = "확인: 통과 | 1. 하신 말씀 | 열어 봤어요\n확인: 안 됨 | 저장하면 목록에 남아요 | 새로 여니 비어요\n확인: 안 됨 | 돌리다 드러난 오류 | 콘솔 오류\n더 좋게: 단추를 크게\n더 좋게: 없음\n판정: 고칠 것 있음";
        let e = read(said, &asked(), vec!["node a.js".into()]);
        assert_eq!(e.got["0"], ("fail", "돌리다 드러난 오류: 콘솔 오류".into()), "기준에 없는 고장은 하신 말씀의 고장이다");
        assert_eq!((e.got["1"].0, e.got.contains_key("2")), ("fail", false));
        assert_eq!(e.better, ["단추를 크게"]);
    }

    #[test]
    fn a_pass_without_trying_is_not_a_pass() {
        let said = "확인: 통과 | 1. 말씀 | 읽어 보니 괜찮아요\n확인: 확인 못 함 | 3. 글 | 기준이 틀림: 말씀과 달라요\n판정: 확인 못 함";
        let e = read(said, &asked(), vec![]);
        assert_eq!((e.got["0"].0, e.got["2"].0), ("unsure", "wrong"));
    }

    #[test]
    fn split_verdicts_wait_for_one_more_eye() {
        let (a, b) = (eye("가", &[("0", "pass", "돼요"), ("1", "pass", "남아요")]), eye("나", &[("0", "pass", "돼요"), ("1", "fail", "비어요")]));
        let w = weigh(&[a, b], &asked(), &BTreeMap::new(), &BTreeSet::from(["0".to_string()]));
        assert_eq!(w["got"], json!({"0": "pass", "2": "unsure"}));
        assert_eq!(w["eyes"]["0"], json!(["가/1", "나/1"]));
        assert_eq!((&w["odd"]["1"], &w["why"]["1"]["r"]), (&json!({"how": "비어요", "ok": ["가/1"]}), &json!("odd")));
        let odd: BTreeMap<String, Odd> = serde_json::from_value(w["odd"].clone()).unwrap();
        let one = Asked { keys: vec!["1".into()], ..asked() };
        let again = weigh(&[eye("다", &[("1", "pass", "남아요")])], &one, &odd, &BTreeSet::new());
        assert_eq!(again["eyes"]["1"], json!(["다/1", "가/1"]), "가른 AI 와 앞서 통과라고 한 AI 를 함께 센다");
    }

    #[test]
    fn what_was_asked_for_is_never_called_wrong() {
        let e = eye("가", &[("0", "wrong", "기준이 틀림: 볼 수 없어요"), ("1", "wrong", "기준이 틀림: 달라요")]);
        let w = weigh(&[e], &asked(), &BTreeMap::new(), &BTreeSet::from(["0".to_string()]));
        assert_eq!((&w["got"]["0"], &w["why"]["0"]["how"], &w["got"]["1"]), (&json!("unsure"), &json!("볼 수 없어요"), &json!("wrong")));
    }

    #[test]
    fn photos_belong_to_the_number_in_their_name() {
        let at = crate::temp::folder("눈-사진");
        for f in ["2-목록.png", "플롭-12-후-3-글.jpg", "shot.png", "9-없는 번호.png"] {
            std::fs::write(at.join(f), "그림").unwrap();
        }
        let got = photos(&at, &asked());
        assert_eq!(got.keys().collect::<Vec<_>>(), ["1", "2"]);
    }
}
