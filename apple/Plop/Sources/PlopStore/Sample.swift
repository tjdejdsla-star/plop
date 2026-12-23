import Foundation
import PlopData

extension Plop {
    /// 미리 보기에 쓰는 plop. 지어낸 본체에 이어져 있어서 누르면 정말로 바뀐다.
    ///
    ///     #Preview { HomeView().environment(Plop.sample) }
    public static var sample: Plop { sample(over: sampleTransport) }

    /// 아직 아무것도 없는 첫날.
    public static var empty: Plop { sample(over: FakeTransport()) }

    private static func sample(over transport: FakeTransport) -> Plop {
        let plop = Plop(id: Computer.hereID, name: "작업실", over: transport)
        plop.wake()
        return plop
    }

    public static var sampleTransport: FakeTransport { sampleTransport(in: "ko") }

    static func sampleTransport(in tongue: String) -> FakeTransport {
        let now = Date.now
        var text = Sample.text
        for (name, days) in [("오늘", 0), ("어제", -1), ("내일", 1)] {
            let day = Calendar.current.date(byAdding: .day, value: days, to: now) ?? now
            let c = Calendar.current.dateComponents([.year, .month, .day], from: day)
            text = text.replacing("@\(name)", with: String(format: "%04d-%02d-%02d", c.year ?? 0, c.month ?? 0, c.day ?? 0))
        }
        for minutes in [2, 20, 90, 600, 3000] {
            text = text.replacing("\"-\(minutes)분\"", with: String(Int(now.timeIntervalSince1970) - minutes * 60))
        }
        let korean = JSON(reading: text) ?? .null
        let whole = tongue == "ko" ? korean : SampleWords.english(korean)
        return FakeTransport(state: whole["state"], answers: whole["answers"].fields)
    }
}

/// 지어낸 하루. 사람도 일도 진짜가 아니다.
private enum Sample {
    static let text = #"""
        {"state": {
          "worker": "running", "report_level": "mid", "signals": {"new": 1}, "memos": {"fresh": 2, "reading": 1, "out": 0},
          "jobs": [
            {"id": 41, "title": "겨울 여행 일정 짜기", "raw": "강릉 1박 2일 일정 짜 줘", "status": "running", "topic": "여행", "engine": "claude", "model": "opus",
             "now": "기차 시간을 맞춰 보는 중", "plan": [{"t": "갈 곳 고르기", "s": "d"}, {"t": "기차 시간 맞추기", "s": "c"}, {"t": "하루씩 나누기", "s": "w"}]},
            {"id": 42, "title": "가계부 표 정리", "status": "running", "waiting": true, "topic": "살림", "engine": "codex"},
            {"id": 43, "title": "책 목록에 표지 붙이기", "status": "queued", "wait_why": "앞의 일이 끝나면 시작해요", "engine": "gemini"},
            {"id": 40, "title": "사진 이름 바꾸기", "status": "failed", "error": "사진 폴더를 찾지 못했어요", "engine": "claude"}],
          "asks": [{"id": 7, "kind": "파일", "title": "가계부 표를 고쳐 쓸까요?", "why": "빈칸을 채우려고 해요", "job": {"id": 42, "title": "가계부 표 정리"}}],
          "done": [{"id": 38, "done_id": 90, "title": "전등 고르기", "day": "@오늘", "at": "09:12", "fresh": true, "topic": "살림",
            "report": {"head": "거실에 맞는 전등 세 가지를 골랐어요", "changes": [{"before": "밝기만 견줌", "after": "크기와 값도 함께 견줬어요"}], "missed": "배송 날짜는 확인하지 못했어요"},
            "next": [{"id": "more", "label": "더 싼 것도 찾기", "do": "follow", "text": "더 싼 것도 찾아 줘", "primary": true}]}],
          "talk": [
            {"id": 1, "role": "me", "text": "이번 주말에 갈 만한 데 있어?", "day": "@어제", "at": "21:03"},
            {"id": 2, "role": "hub", "text": "바다가 보고 싶다면 강릉이 좋아요. 기차로 두 시간이면 닿고, 겨울에는 한적해요.", "day": "@어제", "at": "21:03", "done": true, "engine": "claude", "model": "opus"},
            {"id": 3, "role": "me", "text": "그럼 1박 2일로 일정 짜 줘", "day": "@오늘", "at": "08:40"},
            {"id": 4, "role": "plop", "kind": "route", "text": "여행 스레드에서 일정을 짜고 있어요", "day": "@오늘", "at": "08:40", "done": true,
             "line": {"id": 11, "title": "겨울 여행", "project": "여행", "phase": "run", "now": "기차 시간을 맞춰 보는 중", "step_i": 2, "step_n": 3}},
            {"id": 5, "role": "plop", "kind": "news", "text": "거실에 맞는 전등 세 가지를 골랐어요", "day": "@오늘", "at": "09:12", "done": true,
             "line": {"id": 13, "title": "전등 고르기", "project": "살림", "phase": "new"}}],
          "inbox": {"count": 1, "new": 1,
            "pending": [{"id": 12, "title": "가계부", "project": "살림", "phase": "me", "sub": "가계부 표를 고쳐 쓸까요?", "updated": "-2분",
              "need": {"kind": "ask", "text": "가계부 표를 고쳐 쓸까요?", "sub": "빈칸을 채우려고 해요", "ref": "ask:7", "job": 42,
                "acts": [{"id": "once", "label": "이번만", "rec": true, "call": {"path": "/ask/7", "body": {"allow": true, "scope": "once"}}},
                         {"id": "always", "label": "늘", "call": {"path": "/ask/7", "body": {"allow": true, "scope": "always"}}},
                         {"id": "no", "label": "거절", "call": {"path": "/ask/7", "body": {"allow": false}}}]}}],
            "running": [{"id": 11, "title": "겨울 여행", "project": "여행", "phase": "run", "now": "기차 시간을 맞춰 보는 중", "updated": "-2분"}]},
          "schedule": [{"id": 1, "title": "아침에 날씨 알려 주기", "on": true, "say": "매일 07:30", "next": "@내일 07:30", "rule": {"type": "daily"}, "time": "07:30"}],
          "notice": {"quiet": false, "span": "23:00-07:00", "settings": {"quiet": "23:00-07:00", "done": "away", "problem": "always", "sound": "all"}}
        },
        "answers": {
          "/workbench": {"ok": true, "items": [
            {"id": 12, "title": "가계부", "project": "살림", "phase": "me", "sub": "가계부 표를 고쳐 쓸까요?", "updated": "-2분", "engine": "codex"},
            {"id": 11, "title": "겨울 여행", "project": "여행", "phase": "run", "sub": "기차 시간을 맞춰 보는 중", "updated": "-2분", "engine": "claude", "pinned": true},
            {"id": 13, "title": "전등 고르기", "project": "살림", "phase": "new", "sub": "세 가지를 골랐어요", "updated": "-90분", "engine": "claude"},
            {"id": 14, "title": "책 목록", "phase": "done", "sub": "서른두 권을 모았어요", "updated": "-3000분", "engine": "gemini", "draft": "표지도 붙여 줘", "rev": 2}]},
          "/inbox": {"count": 1, "me": [], "new": [{"id": 13, "title": "전등 고르기", "project": "살림", "phase": "new", "updated": "-90분", "key": "t:13", "n": 1}],
            "news": [{"kind": "msg", "id": 5, "agent": "plop", "who": "plop", "text": "새 판이 나왔어요", "day": "@어제", "at": "18:00", "unread": true}], "me_more": [], "new_loose": []},
          "/threads/11": {"id": 11, "title": "겨울 여행", "project": "여행", "phase": "run", "now": "기차 시간을 맞춰 보는 중", "items": [
            {"kind": "opened", "at": "@오늘 08:40"},
            {"kind": "talk", "id": 3, "who": "me", "text": "그럼 1박 2일로 일정 짜 줘", "at": "@오늘 08:40"},
            {"kind": "step", "job": 41, "round": 0, "t": "일정 짜는 중", "s": "r", "at": "@오늘 08:41", "now": "기차 시간을 맞춰 보는 중", "engine": "claude", "model": "opus",
             "plan": [{"t": "갈 곳 고르기", "s": "d"}, {"t": "기차 시간 맞추기", "s": "c"}, {"t": "하루씩 나누기", "s": "w"}]}]},
          "/threads/12": {"id": 12, "title": "가계부", "project": "살림", "phase": "me",
            "need": {"kind": "ask", "text": "가계부 표를 고쳐 쓸까요?", "sub": "빈칸을 채우려고 해요", "ref": "ask:7", "job": 42,
              "acts": [{"id": "once", "label": "이번만", "rec": true, "call": {"path": "/ask/7", "body": {"allow": true, "scope": "once"}}},
                       {"id": "no", "label": "거절", "call": {"path": "/ask/7", "body": {"allow": false}}}]},
            "items": [{"kind": "talk", "id": 20, "who": "me", "text": "가계부 빈칸 좀 채워 줘", "at": "@오늘 09:30"},
                      {"kind": "job", "id": 42, "title": "가계부 표 정리", "status": "waiting", "at": "@오늘 09:30", "engine": "codex"}]},
          "/projects/cards": {"projects": [
            {"name": "여행", "about": "가고 싶은 곳과 일정", "state": "on", "pinned": true, "updated": "-2분", "threads": [{"id": 11, "title": "겨울 여행", "phase": "run"}]},
            {"name": "살림", "about": "집에서 쓰는 것들", "state": "on", "updated": "-20분", "threads": [{"id": 12, "title": "가계부", "phase": "me"}, {"id": 13, "title": "전등 고르기", "phase": "new"}]}]},
          "/memos": {"items": [
            {"id": 1, "kind": "web", "title": "겨울 바다 산책길", "gist": "바람이 적은 길 다섯 곳", "state": "kept", "url": "https://example.com/walk", "source": "example.com", "fresh": true, "updated": "-90분",
             "proposals": [{"idea": "여행 일정에 넣기", "program": "여행", "why": "숙소에서 걸어갈 수 있어요"}]},
            {"id": 2, "kind": "note", "title": "전등은 따뜻한 색으로", "state": "kept", "raw_notes": "전등은 따뜻한 색으로", "updated": "-600분"}],
            "seg": {"kept": 2, "applied": 0, "folded": 0, "reading": 1}},
          "/capture": {"ok": true, "talk": {"id": 6}}
        }}
        """#
}

extension Computers {
    /// 컴퓨터가 없는 사람이 둘러보는 앱. 지어낸 하루가 들어 있고 아무 데도 이어지지 않는다.
    public static func tour() -> Computers {
        let tongue = Bundle.module.preferredLocalizations.first ?? "ko"
        let computers = Computers(keeping: nil) { _ in Plop.sampleTransport(in: tongue) }
        computers.add(Computer(id: Computer.hereID, name: "plop"))
        computers.plop?.wake()
        return computers
    }
}
