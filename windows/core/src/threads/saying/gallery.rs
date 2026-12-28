//! 같은 결과에서 나온 그림을 한 자리에 모은다. 카드의 파일·원본 주소와 설명은 손대지 않는다.
use super::{bare, pics};
use crate::prelude::*;
use crate::threads::text::ask_text;

fn comparison(item: &Value) -> bool {
    if item["kind"] != "image" || truthy(&item["word"]) {
        return false;
    }
    let name = bare(st(&item["name"])).to_lowercase();
    ["전후", "전후사진", "전후비교", "전과후", "전과후비교", "beforeafter", "beforeandafter"].iter().any(|part| name.ends_with(part))
}

fn supporting_video(item: &Value) -> bool {
    let name = bare(st(&item["name"])).to_lowercase();
    ["모습", "동작영상", "작동영상", "시연영상", "시연", "녹화", "미리보기", "demo", "preview", "walkthrough"].iter().any(|part| name.ends_with(part))
}

// 사용자가 직접 요구한 매체를 우선한다. 첨부나 참고 메모에 있는 단어로 순서를 정하지 않는다.
fn preference(raw: &str) -> (&'static str, bool) {
    let ask = bare(raw);
    let mentions = |words: &[&str]| words.iter().any(|word| ask.contains(word));
    let skip_movie = mentions(&[
        "영상말고",
        "영상은말고",
        "영상이아니라",
        "영상빼",
        "영상은빼",
        "영상은제외",
        "영상없이",
        "영상은필요없",
        "영상필요없",
        "withoutvideo",
        "withoutavideo",
        "novideo",
        "notavideo",
    ]);
    let first = if !skip_movie
        && mentions(&[
            "영상으로",
            "영상을만들",
            "영상만들",
            "영상제작",
            "영상먼저",
            "영상부터",
            "영상을보여",
            "영상보여",
            "영상이보고",
            "mp4",
            "makeavideo",
            "asavideo",
            "showthevideo",
            "showmeavideo",
            "playthevideo",
        ]) {
        "video"
    } else if mentions(&["전후사진먼저", "전후사진부터", "전후비교먼저", "전과후먼저", "beforeandafterfirst"]) {
        "compare"
    } else if mentions(&["시험화면", "테스트화면", "직접눌러", "직접조작", "체험", "interactive"]) {
        "try"
    } else if mentions(&["전후사진", "전후비교", "전과후", "beforeandafter"]) {
        "compare"
    } else if mentions(&["사진먼저", "사진부터", "그림먼저", "사진으로", "이미지로만들", "포스터를만들", "포스터먼저", "photosfirst", "imagesfirst"])
    {
        "photos"
    } else {
        ""
    };
    (first, !skip_movie && mentions(&["영상", "video", "mp4"]))
}

fn eligible(block: &Value) -> bool {
    block["t"] == "pics"
        && block["look"] != "screens"
        && block["items"].as_array().is_some_and(|a| {
            !a.is_empty()
                && a.iter()
                    .all(|item| matches!(st(&item["kind"]), "image" | "page" | "video") && truthy(&item["url"]) && !st(&item["url"]).contains("preview=html"))
        })
}

pub(super) fn collect(said: &mut Vec<Value>, raw: &str, own: Option<&Value>) {
    let places: Vec<_> = said.iter().enumerate().filter_map(|(n, b)| eligible(b).then_some(n)).collect();
    let (Some(&start), Some(&last)) = (places.first(), places.last()) else { return };
    // 설명서의 소제목·단계나 서로 다른 전후 쌍을 가로질러 그림을 옮기지 않는다.
    if said[start..=last].iter().any(|b| !eligible(b) && b["t"] != "p") {
        return;
    }
    let all: Vec<_> = places.iter().flat_map(|&n| said[n]["items"].as_array().into_iter().flatten()).collect();
    if all.len() < 2 {
        return;
    }
    let count = |kind: &str| all.iter().filter(|i| i["kind"] == kind).count();
    let pages = count("page");
    let videos = count("video");
    let paired = all.windows(2).filter(|w| w[0]["kind"] == "image" && w[1]["kind"] == "image" && w[0]["word"] == "전" && w[1]["word"] == "후").count();
    let joined = all.iter().filter(|i| comparison(i)).count();
    // 묶음은 pairs()가 확정한 전후만 받는다. 글에서 우연히 이어진 '전', '후'는 섞지 않는다.
    let many = paired > 1 && all.iter().filter(|i| i["pane"] == "compare").count() == 2 * paired;
    if paired > 1 && !many {
        return;
    }
    let extra_pair = paired == 1 && joined == 1;
    if videos + pages == 0 && !extra_pair && !many {
        // 한 줄로 잘 묶인 사진, 본문에서 설명과 함께 쓴 사진, 서로 다른 화면 비율은 그대로.
        if places.len() == 1 || paired > 0 || all.iter().any(|i| truthy(&i["say"])) || last + 1 == start + places.len() {
            return;
        }
    }
    let tries = all.iter().filter(|i| i["kind"] == "page" && i["interaction"] == "try").count();
    let primary = own.and_then(|i| i["url"].as_str());
    let ask = ask_text(raw).to_lowercase();
    let (preference, asks_video) = preference(&ask);
    let mut seen = std::collections::HashMap::<&str, usize>::new();
    let mut entries: Vec<(u8, &str, Value)> = vec![];
    for item in all {
        let url = st(&item["url"]);
        if many && item["pane"] == "compare" {
            // 두 사진이 정렬 중에 떨어지지 않도록 같은 우선순위를 준다.
            entries.push((if preference == "compare" { 0 } else { 4 }, "compare", item.clone()));
            continue;
        }
        if let Some(&index) = seen.get(url) {
            // 같은 주소에 나중에 붙은 설명도 보존한다. 서로 다른 용도로 인용한 그림은 옮기지 않는다.
            let prior = &mut entries[index].2;
            for field in ["kind", "word", "name", "say", "interaction", "thumb", "ratio"] {
                if !truthy(&item[field]) {
                    continue;
                }
                if !truthy(&prior[field]) {
                    prior[field] = item[field].clone();
                } else if prior[field] != item[field] {
                    return;
                }
            }
            continue;
        }
        seen.insert(url, entries.len());
        let requested = Some(url) == primary;
        let pane = match st(&item["kind"]) {
            "page" if item["interaction"] == "try" => "try",
            "page" => "page",
            "video" if tries == 1 && videos == 1 && !requested && !asks_video && supporting_video(item) => "more-video",
            "video" => "video",
            _ if extra_pair && matches!(st(&item["word"]), "전" | "후") => "more-photos",
            _ if !many && (paired == 1 && matches!(st(&item["word"]), "전" | "후") || comparison(item)) => "compare",
            _ => "photos",
        };
        let order = match pane {
            "more-video" => 8,
            "more-photos" => 9,
            _ if pane == preference => 0,
            _ if requested => 1,
            "try" => 2,
            "page" => 3,
            "compare" => 4,
            "video" => 5,
            _ => 6,
        };
        entries.push((order, pane, item.clone()));
    }
    if entries.is_empty() {
        return;
    }
    let tabs = many || entries.iter().any(|(_, id, _)| *id != entries[0].1);
    if !tabs && places.len() == 1 && seen.len() == said[start]["items"].as_array().unwrap().len() {
        return;
    }
    if tabs {
        entries.sort_by_key(|v| v.0);
    }
    let items: Vec<_> = entries
        .into_iter()
        .map(|(_, pane, mut item)| {
            if tabs {
                item["pane"] = json!(pane);
                // 합본을 따로 받은 경우 자동 촬영 두 장 모두에 전후 모습이 들어 있을 수 있다.
                if pane == "more-photos" {
                    item["word"] = json!(if item["word"] == "전" { "사진 1" } else { "사진 2" });
                }
            }
            item
        })
        .collect();
    let block = if tabs { json!({"t":"pics","look":"gallery","items":items}) } else { pics(items) };
    for &i in places.iter().rev() {
        said.remove(i);
    }
    // 여러 화면의 전후는 긴 글이나 표 뒤에 접히지 않게 한다. 별도 문서 표지와 화면 묶음은 앞에 둔다.
    let at = said[..start].iter().rposition(|b| if many { b["t"] == "pics" } else { b["t"] != "p" }).map_or(0, |i| i + 1);
    said.insert(at, block);
}

#[cfg(test)]
mod tests {
    use super::*;

    fn media() -> Vec<Value> {
        vec![
            pics(vec![json!({"kind":"image","name":"적용 전과 후","say":"오른쪽이 적용 후예요","url":"/combined"})]),
            json!({"t":"p","text":"세기를 바꿔 봐요."}),
            pics(vec![
                json!({"kind":"page","interaction":"try","name":"직접 조절하는 시험 화면","url":"/try","thumb":"/thumb"}),
                json!({"kind":"video","name":"일렁이는 모습","url":"/motion","thumb":"/poster"}),
            ]),
            pics(vec![json!({"kind":"image","word":"전","url":"/old"}), json!({"kind":"image","word":"후","url":"/new"})]),
        ]
    }
    fn names(b: &Value) -> Vec<&str> {
        b["items"].as_array().unwrap().iter().map(|i| st(&i["pane"])).collect()
    }

    #[test]
    fn the_trial_and_the_comparison_share_one_place_without_losing_originals() {
        let mut answer = media();
        collect(&mut answer, "실제로 일렁이는 테스트 화면을 보여 주세요.", None);
        assert_eq!(answer.len(), 2);
        assert_eq!(answer[0]["look"], "gallery");
        assert_eq!(names(&answer[0]), ["try", "compare", "more-video", "more-photos", "more-photos"]);
        assert_eq!(answer[0]["items"][1]["say"], "오른쪽이 적용 후예요");
        assert_eq!(answer[0]["items"][3]["word"], "사진 1");
        assert_eq!(answer[0]["items"][4]["word"], "사진 2");
        assert_eq!(answer[1]["text"], "세기를 바꿔 봐요.");
        let urls: Vec<_> = answer[0]["items"].as_array().unwrap().iter().map(|i| st(&i["url"])).collect();
        assert_eq!(urls, ["/try", "/combined", "/motion", "/old", "/new"]);
    }
    #[test]
    fn requested_video_or_comparison_goes_first_and_unrelated_videos_stay_visible() {
        for (ask, expected) in [
            ("동영상으로 만들어 줘", "video"),
            ("전후 사진을 보여 줘", "compare"),
            ("Make a video", "video"),
            ("영상을 보여 줘", "video"),
            ("전후 사진 먼저, 시험 화면도 함께", "compare"),
            ("Play the video", "video"),
            ("영상 말고 시험 화면", "try"),
            ("시험 화면 만들어 줘\n\n[첨부]\n- 영상.mp4", "try"),
        ] {
            let mut answer = media();
            collect(&mut answer, ask, None);
            assert_eq!(names(&answer[0])[0], expected);
        }
        let mut answer = media();
        collect(&mut answer, "영상 말고 시험 화면만", None);
        assert!(names(&answer[0]).contains(&"more-video"));
        let mut answer = media();
        collect(&mut answer, "만들어 줘", Some(&json!({"url":"/motion"})));
        assert_eq!(names(&answer[0])[0], "video");
        let mut answer = media();
        answer[2]["items"][1]["name"] = json!("인터뷰");
        collect(&mut answer, "시험 화면과 인터뷰를 보여 줘", None);
        assert!(names(&answer[0]).contains(&"video"));
    }
    #[test]
    fn one_comparison_and_different_photos_are_not_mistaken_for_duplicates() {
        let mut answer = media();
        answer[0]["items"][0]["name"] = json!("별도 포스터");
        collect(&mut answer, "직접 조작해 보고 싶어", None);
        assert_eq!(names(&answer[0]), ["try", "compare", "compare", "photos", "more-video"]);
        assert_eq!(answer[0]["items"][1]["word"], "전");
        assert_eq!(answer[0]["items"][2]["word"], "후");
    }
    #[test]
    fn keep_steps_and_sections_in_place() {
        for kind in ["li", "h", "code", "table"] {
            let mut answer = media();
            answer[1]["t"] = json!(kind);
            let old = answer.clone();
            collect(&mut answer, "따라 해 보기", None);
            assert_eq!(answer, old);
        }
    }
    #[test]
    fn group_scattered_photos_once_and_preserve_prose() {
        let image = |url: &str| pics(vec![json!({"kind":"image","url":url})]);
        let mut answer = vec![image("/a"), json!({"t":"p","text":"가나다"}), image("/b"), image("/a")];
        collect(&mut answer, "사진", None);
        assert_eq!(answer.len(), 2);
        assert_eq!(answer[0]["look"], "row");
        assert_eq!(answer[0]["items"].as_array().unwrap().len(), 2);
        assert_eq!(answer[1]["text"], "가나다");
    }
    #[test]
    fn one_result_may_be_a_photo_and_a_later_caption_is_preserved() {
        let mut answer = media();
        answer.insert(0, pics(vec![json!({"kind":"image","name":"포스터","url":"/poster-cover"})]));
        answer.push(pics(vec![json!({"kind":"image","name":"포스터","say":"가로형","url":"/poster-cover"})]));
        collect(&mut answer, "사진 먼저", None);
        assert_eq!(names(&answer[0])[0], "photos");
        assert_eq!(answer[0]["items"][0]["say"], "가로형");
        assert_eq!(answer[0]["items"].as_array().unwrap().len(), 6);
        let mut separate = media();
        separate.push(pics(vec![json!({"kind":"image","url":"/combined","say":"두 번째 설명"})]));
        let original = separate.clone();
        collect(&mut separate, "", None);
        assert_eq!(separate, original);
    }
    #[test]
    fn keep_each_file_type_in_its_own_pane() {
        let mut a = media();
        a.push(pics(vec![json!({"kind":"page","name":"참고 페이지","url":"/web"}), json!({"kind":"video","name":"다른 영상","url":"/other"})]));
        collect(&mut a, "", None);
        assert_eq!(names(&a[0]), ["try", "page", "compare", "video", "video", "more-photos", "more-photos"]);
        assert!(a[0]["items"].as_array().unwrap().iter().all(|item| match st(&item["pane"]) {
            "compare" | "photos" | "more-photos" => item["kind"] == "image",
            "try" | "page" => item["kind"] == "page",
            "video" | "more-video" => item["kind"] == "video",
            _ => false,
        }));
    }
}
