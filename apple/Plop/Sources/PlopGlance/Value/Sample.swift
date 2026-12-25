import Foundation
import PlopData

extension Kept {
    /// 위젯을 고르는 창과 갤러리에 보이는 지어낸 하루.
    nonisolated static var sample: Kept {
        var glance = Glance()
        glance.at = .now
        glance.works = [
            Glance.Work(
                id: "thread.11", title: say("겨울 여행 일정"), now: say("기차 시간을 맞춰 보는 중"), ai: .claude,
                steps: [
                    Glance.Work.Step(title: say("갈 곳 고르기"), state: .done), Glance.Work.Step(title: say("기차 시간 맞추기"), state: .now),
                    Glance.Work.Step(title: say("하루씩 나누기"), state: .ahead),
                ],
                place: URL(string: "plop://thread/11"), project: say("겨울 여행")),
            Glance.Work(id: "thread.14", title: say("책 목록에 표지 붙이기"), now: say("표지를 찾는 중"), ai: .gemini, steps: [], place: URL(string: "plop://thread/14")),
        ]
        glance.nexts = [Glance.Work(id: "job.43", title: say("사진 이름 바꾸기"), now: say("앞의 일이 끝나면 시작해요"), ai: nil, steps: [], place: URL(string: "plop://home"))]
        let calls = [("deny", say("거절")), ("once", say("이번만")), ("allow", say("허용"))]
        glance.asks = [
            Glance.Ask(
                id: "ask:7", text: say("가계부 표를 고쳐 쓸까요?"), title: say("가계부 정리"), line: nil, ai: .codex, isBlock: true,
                acts: calls.map { Glance.Ask.Act(id: $0.0, label: $0.1, isBest: $0.0 == "allow", call: Call(.post, "/")) }, check: nil, place: URL(string: "plop://turns")),
            Glance.Ask(id: "mine:3", text: say("전등 고른 것 살펴보기"), title: say("전등 고르기"), line: nil, ai: .claude, isBlock: false, acts: [], check: 3, place: URL(string: "plop://turns")),
            Glance.Ask(id: "ask:9", text: say("어느 날 떠날까요?"), title: say("겨울 여행 일정"), line: nil, ai: .claude, isBlock: true, acts: [], check: nil, place: URL(string: "plop://turns")),
        ]
        glance.makes = [
            Glance.Made(id: 90, title: say("전등 고르기"), line: say("거실에 맞는 전등 세 가지를 골랐어요"), at: .now, picture: nil, kind: "doc", file: "전등.md", isFresh: true, place: URL(string: "plop://result/38")),
            Glance.Made(id: 89, title: say("책 목록"), line: say("서른두 권을 한 표로 모았어요"), at: .now, picture: nil, kind: "file", file: "books.csv", isFresh: false, place: URL(string: "plop://result/37")),
            Glance.Made(id: 88, title: say("주간 식단"), line: say("일주일 식단과 장볼 것을 적었어요"), at: .now, picture: nil, kind: "page", file: "식단.html", isFresh: false, place: URL(string: "plop://result/36")),
        ]
        return Kept(glance)
    }
}
