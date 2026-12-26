//! 글이 캘린더·메일·드라이브 이야기인지, 그 안에서 무엇을 바라는지를 낱말로 어림한다.
//! 사용자의 말("넣어 줘")과, 앞 대화까지 읽고 지은 일 이름("치과 일정 넣기")을 같이 알아듣는다.
use super::{find, Kind};
use crate::threads::text::rx;
use crate::util::one_line;

/// 이보다 긴 글은 낱말로 어림하지 않고, 읽는 AI 가 본다
const LONG: usize = 600;

rx!(
    WHEN,
    r"오늘|내일|모레|글피|어제|그제|이번 ?주|다음 ?주|지난 ?주|이번 ?달|다음 ?달|주말|[월화수목금토일]요일|\d{1,2} ?월|\d{1,2} ?일|\d{1,2} ?시|오전|오후|아침|점심|저녁|언제"
);
rx!(CALENDAR, r"(?i)캘린더|달력|calendar");
rx!(PLANS, r"(?i)일정|약속|스케줄|스케쥴|회의|미팅|schedule");
rx!(PAPER, r"일정표|시간표|계획표|계획서|회의록|회의 ?자료|안내문");
rx!(MAIL, r"(?i)이메일|메일|e-?mail|gmail|편지함|inbox");
rx!(MAIL_NOT, r"(?i)메일 ?주소 ?(형식|검사|정규식)|메일링|메일침프|mailchimp");
rx!(DRIVE, r"(?i)드라이브|google ?drive|구글 ?(문서|시트|스프레드시트|슬라이드|독스|닥스)|google ?(docs|sheets|slides)");
rx!(DRIVE_NOT, r"(?i)(하드|외장|usb|ssd|디스크|c|d) ?드라이브|드라이브 ?스루|드라이버|원드라이브 설치");
rx!(REMOVE, r"지워|지우|삭제|없애|휴지통|취소 ?(?:해|하기|시켜|시키)");
rx!(SEND, r"보내|전송|발송|(?:답장|회신|공유|초대|전달) ?(?:해|하기)");
// 받은 것을 말하거나 보내지 말라는 말
rx!(SEND_NOT, r"보내 ?준|보낸|보내온|보내왔|보내셨|(?:보내|전송하|발송하)지 ?(?:는 ?)?(?:마|말|않)|초안만");
rx!(
    WRITE,
    r"초안|써 ?줘|쓰기|작성|추가(?:$|[^로적])|등록|업로드|라벨|넣어|넣기|잡아|잡기|적어|적기|만들어|만들기|올려|올리기|옮겨|옮기|바꿔|바꾸|미뤄|미루|당겨|당기기|고쳐|고치|(?:수정|변경|저장|표시) ?(?:해|하기)|정리해 ?둬"
);
rx!(
    TAKE,
    r"(?:파일|첨부(?:물)?|문서|자료)(?:을|를)?\s*(?:받아\s*(?:줘|주)|받기|내려\s*받|다운로드|다운받)|(?:다운로드|내려받아|다운받아)\s*(?:해\s*)?(?:줘|주)|첨부\s*파일.{0,12}저장해"
);
rx!(PUT, r"올려|올리기|업로드|넣어|폴더.{0,15}저장");

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Act {
    Read,
    /// 내 계정 안에 적기(일정, 초안)
    Write,
    /// 다른 사람에게 가기
    Out,
    Remove,
    Upload,
    Download,
}

pub struct Hit {
    pub kind: &'static Kind,
    pub act: Act,
}

/// 글이 말하는 연결 → (연결, 이름을 짚어 말했나). 약한 낱말(일정, 약속)은 때를 함께 말해야 잡고, 이름을 짚은 것 뒤에 온다.
pub fn mentioned(text: &str) -> Vec<(&'static Kind, bool)> {
    let t = one_line(text);
    if t.chars().count() > LONG {
        return vec![];
    }
    let mut ids: Vec<(&str, bool)> = vec![];
    ids.extend(CALENDAR.is_match(&t).then_some(("calendar", true)));
    ids.extend((MAIL.is_match(&t) && !MAIL_NOT.is_match(&t)).then_some(("mail", true)));
    ids.extend((DRIVE.is_match(&t) && !DRIVE_NOT.is_match(&t)).then_some(("drive", true)));
    if !CALENDAR.is_match(&t) && PLANS.is_match(&t) && WHEN.is_match(&t) && !PAPER.is_match(&t) {
        ids.push(("calendar", false));
    }
    ids.into_iter().filter_map(|(id, named)| Some((find(id)?, named))).collect()
}

fn act(t: &str) -> Act {
    match () {
        _ if REMOVE.is_match(t) => Act::Remove,
        _ if SEND.is_match(t) && !SEND_NOT.is_match(t) => Act::Out,
        _ if WRITE.is_match(t) => Act::Write,
        _ => Act::Read,
    }
}

/// 연결을 써야 하는 부탁이면 그 연결과 바라는 것.
pub fn detect(text: &str) -> Option<Hit> {
    let (kind, named) = mentioned(text).into_iter().next()?;
    let t = one_line(text);
    let mut want = act(&t);
    if matches!(want, Act::Read | Act::Write) {
        if ["mail", "drive"].contains(&kind.id) && TAKE.is_match(&t) {
            want = Act::Download;
        } else if kind.id == "drive" && PUT.is_match(&t) {
            want = Act::Upload;
        }
    }
    // "내일 회의 취소해 줘"는 누구에게 하는 말인지 낱말로는 모른다
    (named || matches!(want, Act::Read | Act::Write)).then_some(Hit { kind, act: want })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_line_names_its_service_and_what_it_wants() {
        for (text, id, want) in [
            ("내일 일정 뭐 있어?", "calendar", Act::Read),
            ("캘린더에 치과 넣어 줘", "calendar", Act::Write),
            ("치과 일정 내일 3시로 미뤄 줘", "calendar", Act::Write),
            ("안 읽은 메일 정리해서 보여 줘", "mail", Act::Read),
            ("민수에게 메일 보내 줘", "mail", Act::Out),
            ("민수가 보낸 메일 찾아 줘", "mail", Act::Read),
            ("메일 초안만 써 줘, 보내지는 말고", "mail", Act::Write),
            ("그 메일 지워 줘", "mail", Act::Remove),
            ("메일 첨부파일 받아 줘", "mail", Act::Download),
            ("드라이브에 보고서 올려 줘", "drive", Act::Upload),
            ("구글 문서에서 회의 내용 찾아 줘", "drive", Act::Read),
        ] {
            let hit = detect(text).unwrap_or_else(|| panic!("{text}"));
            assert_eq!((hit.kind.id, hit.act), (id, want), "{text}");
        }
    }

    #[test]
    fn other_talk_is_left_alone() {
        for text in [
            "안녕",
            "외장 드라이브 추천해 줘",
            "그래픽 드라이버 업데이트",
            "메일링 서비스 비교해 줘",
            "내일 시간표 짜 줘",
            "회의 어떻게 준비해?",
            "내일 회의 취소해 줘",
        ] {
            assert!(detect(text).is_none(), "{text}");
        }
        assert!(detect(&"캘린더 ".repeat(200)).is_none());
    }

    #[test]
    fn two_services_can_be_asked_at_once() {
        let ids: Vec<&str> = mentioned("오늘 일정이랑 새 메일 알려 줘").iter().map(|(k, _)| k.id).collect();
        assert_eq!(ids, ["mail", "calendar"]);
    }
}
