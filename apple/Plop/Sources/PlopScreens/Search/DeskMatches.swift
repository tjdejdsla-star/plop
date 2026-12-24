#if os(macOS)
import PlopData
import PlopDesign
import PlopStore

extension Command {
    /// ">" 로 부르는 것까지 모두. 창이 하는 일은 deeds 로 받는다.
    static func desk(_ deeds: [SearchDeed], _ manner: Taste.Manner) -> [Command] {
        let own = deeds.map { Command(.deed($0.title), $0.title, $0.icon, $0.words) }
        let places: [(Place, String, String)] = [
            (.home, say("홈"), "home 처음"), (.bench, say("작업실"), "workspace 스레드 목록"), (.turns, say("내 차례"), "my turn inbox 허락 답"),
            (.memos, say("메모"), "memos notes 노트"), (.made, say("만든 것"), "made results 결과 파일 그림"), (.auto(.bookings), say("자동화"), "automations 예약 반복"),
            (.record, say("기록"), "history log 대화"),
        ]
        let start = [
            Command(.newThread(), say("새 스레드"), .plus, "new thread 맡기기"), Command(.booking(nil), say("새 자동화"), .plus, "new automation schedule 예약 알람"),
        ]
        let opens = places.map { Command($0.0, say("\($0.1) 열기"), .hand, "open " + $0.2) }
        let looks = [
                Command(.manner(manner == .simple ? .detail : .simple), manner == .simple ? say("자세히 보기") : say("간단히 보기"), .grid, "simple detailed view 보기 방식"),
                Command(.light(.light), say("밝은 화면"), .sun, "light theme 라이트 모드"),
                Command(.light(.dark), say("어두운 화면"), .moon, "dark theme 다크 모드"),
                Command(.light(.system), say("화면은 시스템 설정대로"), .half, "system theme auto 자동 모드"),
                Command(.settings(nil), say("설정 열기"), .settings, "settings preferences"),
            ]
        let rest = [
                Command(.stopAll, say("모두 멈추기"), .stop, "stop all 그만 중지"),
                Command(.projects, say("프로젝트 모두 보기"), .project, "projects 폴더"),
                Command(.archive, say("보관한 스레드"), .archive, "archive 보관함"),
                Command(.pair, say("아이폰 잇기"), .phone, "pair iphone 연결 큐알"),
                Command(.hold(true), say("새 일 잠시 멈추기"), .pause, "pause 일시정지"),
                Command(.hold(false), say("멈춘 일 다시 시작하기"), .retry, "resume 재개"),
            ]
        return [Array(own.prefix(1)), start, opens, Array(own.dropFirst().prefix(1)), looks, Array(own.dropFirst(2)), rest].flatMap(\.self)
    }
}

/// Mac 의 찾기가 놓는 차례와 이름.
extension Matches {
    /// 아직 아무것도 치지 않았을 때: 최근 스레드부터.
    static func rest(_ rows: [Bench], _ others: [Outside], _ said: [String]) -> [MatchGroup] {
        let newest = rows.sorted { ($0.updated ?? .distantPast) > ($1.updated ?? .distantPast) }
        return [
            MatchGroup("recent", say("최근"), newest.prefix(8).map(row)),
            MatchGroup("outside", say("다른 앱에서 하던 대화"), others.prefix(6).map(outside)),
            MatchGroup("said", say("최근에 찾은 말"), said.map { Match(id: "said:\($0)", title: $0, look: .icon(.history), deed: .type($0)) }),
        ].compactMap(\.self)
    }

    static func desk(_ search: Search, commands: [Command], settings: [SettingItem], spots: [Sighting], root: String?) -> [MatchGroup] {
        let text = search.text.trimmingCharacters(in: .whitespacesAndNewlines)
        if text.hasPrefix(">") {
            let sift = Sift(text.dropFirst().trimmingCharacters(in: .whitespaces))
            return [MatchGroup("commands", say("명령"), commands.filter { sift?.finds($0.hay) ?? true }.map(command))].compactMap(\.self)
        }
        guard !text.isEmpty else { return [] }
        let ask = Match(id: "ask", title: text, look: .icon(.send), deed: .ask(text))
        return (search.place.map { only($0, search.results) } ?? all(search, Sift(text), commands, SettingItem.find(text, in: settings), spots, root))
            + [MatchGroup("ask", say("맡기기"), [ask])].compactMap(\.self)
    }

    private static func all(_ search: Search, _ sift: Sift?, _ commands: [Command], _ items: [SettingItem], _ spots: [Sighting], _ root: String?) -> [MatchGroup] {
        let near = search.near, results = search.results
        return [
            MatchGroup("threads", say("스레드"), near.threads.prefix(12).map(row)),
            MatchGroup("projects", say("프로젝트"), near.projects.prefix(6).map { Match(id: "project:\($0.name)", title: $0.name, look: .project($0.name), deed: .go(.room($0.name))) }),
            MatchGroup("made", say("만든 것"), results.filter { $0.kind == .file || $0.kind == .photo }.prefix(6).map(found)),
            MatchGroup("results", say("끝난 일"), results.filter { $0.kind == .plop && $0.memo == nil }.prefix(6).map(found)),
            MatchGroup("memos", say("메모"), near.memos.prefix(6).map { Match(id: "memo:\($0.id)", title: $0.title, look: .icon(.memo), deed: .go(.memo($0.id))) }
                + results.filter { $0.memo != nil }.prefix(6).map(found)),
            MatchGroup("auto", say("자동화"), near.bookings.prefix(6).map(booking)),
            MatchGroup("commands", say("명령"), commands.filter { sift?.finds($0.hay) ?? false }.map(command)),
            MatchGroup("settings", say("설정"), items.prefix(6).map(item)),
            MatchGroup("files", say("파일"), root.map { root in spots.prefix(15).map { spot($0, root) } } ?? []),
            MatchGroup("talks", say("나눈 대화"), results.filter { $0.kind == .talk }.prefix(6).map(found)),
            MatchGroup("outside", say("다른 앱에서 하던 대화"), search.outside.prefix(6).map(outside)),
        ].compactMap(\.self)
    }

    /// 한 군데에서만 찾을 때. 새 답이 올 때까지 남아 있는 앞의 것에서도 바로 거른다.
    private static func only(_ kind: Found.Kind, _ results: [Found]) -> [MatchGroup] {
        let title = switch kind {
        case .talk: say("나눈 대화")
        case .file, .photo: say("만든 것")
        case .plop, .note: say("끝난 일")
        }
        return [MatchGroup("only", title, results.filter { $0.kind == kind && $0.memo == nil }.map(found))].compactMap(\.self)
    }

    private static func row(_ one: Bench) -> Match {
        Match(
            id: "thread:\(one.id)", title: one.title, sub: one.line, note: one.updated.map { Moment.brief($0) },
            look: one.worker.map { .engine($0.ai) } ?? .mark(nil), deed: .go(.thread(one.id)), side: one.project ?? "", mark: one.phase.mark.sign)
    }

    /// 그 일이 있던 곳은 오른쪽에 적지 않는다. 어디의 것인지는 작은 글에 있다.
    private static func found(_ one: Found) -> Match {
        var hit = result(one)
        hit.note = one.at.map { Moment.brief($0) }
        return hit
    }

    private static func item(_ one: SettingItem) -> Match {
        Match(id: "setting:\(one.title)", title: one.title, look: .icon(.settings), deed: .go(one.place), side: one.place.settingTitle)
    }

    private static func spot(_ one: Sighting, _ root: String) -> Match {
        Match(id: "spot:\(one.id)", title: one.path, sub: one.text, look: .icon(.text), deed: .go(.page(one.path, in: root)), side: say("\(one.line)행"))
    }
}
#endif
