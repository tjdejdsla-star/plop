import Foundation
import PlopData
import PlopDesign
import PlopStore

/// 찾은 것 하나. 어디서 왔든 같은 꼴로 놓고, 화살표가 이것을 하나씩 짚는다.
struct Match: Identifiable, Equatable {
    enum Look: Equatable { case mark(PlopDesign.Mark?), icon(Icon), engine(AI), project(String) }
    enum Deed: Equatable {
        case go(Place)
        /// 다른 앱의 대화를 스레드로 가져온다.
        case bring(Outside)
        /// 찾는 칸에 그 말을 넣는다.
        case type(String)
        /// 찾은 것이 없으면 그 말로 바로 맡긴다.
        case ask(String)
        case light(Taste.Light)
        /// 새 일을 시작하지 않게 멈추거나 다시 시작한다.
        case hold(Bool)
        case stopAll
        case manner(Taste.Manner)
        /// 창이 하는 일(`SearchDeed` 의 이름).
        case deed(String)
    }

    let id: String
    let title: String
    /// 누가 했는지. 이름과 작은 글 사이에 놓인다(아이폰).
    var model: String?
    var sub: String?
    var note: String?
    let look: Look
    let deed: Deed
    /// Mac 의 오른쪽 칸: 프로젝트나 쪽의 이름, 그리고 상태.
    var side: String?
    var mark: PlopDesign.Mark?
}

/// 같은 갈래의 묶음.
struct MatchGroup: Identifiable, Equatable {
    /// 접었을 때 보이는 줄 수.
    static let short = 5

    let id: String
    let title: String
    let hits: [Match]

    init?(_ id: String, _ title: String, _ hits: [Match]) {
        guard !hits.isEmpty else { return nil }
        self.id = id
        self.title = title
        self.hits = hits
    }

    var isLong: Bool { hits.count > Self.short }

    func shown(_ open: Set<String>) -> ArraySlice<Match> { open.contains(id) || !isLong ? hits[...] : hits.prefix(Self.short) }
}

/// 이름으로 바로 부르는 것. 메뉴에 있는 자리와, 바로 하는 일.
struct Command {
    let deed: Match.Deed
    let title: String
    let icon: Icon
    let hay: Sift.Hay

    init(_ place: Place, _ title: String, _ icon: Icon, _ words: String = "") { self.init(.go(place), title, icon, words) }

    init(_ deed: Match.Deed, _ title: String, _ icon: Icon, _ words: String) {
        self.deed = deed
        self.title = title
        self.icon = icon
        hay = Sift.Hay(title, words)
    }

    /// 아무것도 치지 않았을 때 보이는 것까지 차례대로.
    static let front = 4

    static func all() -> [Command] {
        [
            Command(.newThread(), say("새 스레드"), .write, say("시작 맡기기 새로")),
            Command(.turns, say("내 차례"), .check, say("허락 답 기다리는 것")),
            Command(.record, say("대화 기록"), .history, say("기록 대화 이어서")),
            Command(.booking(nil), say("새 자동화"), .auto, say("예약 반복 알람 매일")),
            Command(.home, say("첫 화면"), .plop, say("홈 처음")),
            Command(.bench, say("작업실"), .work, say("스레드 목록")),
            Command(.projects, say("프로젝트"), .project, say("폴더")),
            Command(.memos, say("메모"), .memo, say("적어 둔 것 노트")),
            Command(.made, say("만든 것"), .made, say("결과 파일 그림")),
            Command(.auto(.bookings), say("자동화"), .auto, say("예약 반복")),
            Command(.archive, say("보관함"), .archive, say("보관한 스레드")),
            Command(.pair, say("아이폰 잇기"), .phone, say("연결 기기 큐알")),
            Command(.light(.dark), say("화면을 어둡게"), .sun, say("다크 모드 밤")),
            Command(.light(.light), say("화면을 밝게"), .sun, say("라이트 모드 낮")),
            Command(.light(.system), say("밝기를 시스템과 같게"), .sun, say("자동 모드")),
            Command(.hold(true), say("새 일 잠시 멈추기"), .pause, say("일시정지")),
            Command(.stopAll, say("하던 일 모두 멈추기"), .stop, say("그만 중지 취소")),
            Command(.hold(false), say("멈춘 일 다시 시작하기"), .retry, say("재개 이어서")),
        ]
    }
}

/// 가게가 찾은 것을 화면의 묶음으로.
enum Matches {
    static func found(_ search: Search, commands: [Command], settings: [SettingItem]) -> [MatchGroup] {
        let near = search.place == nil ? search.near : Search.Near()
        let text = search.text.trimmingCharacters(in: .whitespacesAndNewlines)
        let sift = search.place == nil ? Sift(text) : nil
        let asked = commands.filter { sift?.finds($0.hay) ?? false }
        let set = search.place == nil ? SettingItem.find(text, in: settings) : []
        // 고른 곳의 것만. 새 답이 올 때까지 남아 있는 앞의 것에서도 바로 거른다
        let results = search.place.map { place in search.results.filter { $0.kind == place && ($0.memo == nil || place == .note) } } ?? search.results
        return [
            MatchGroup("threads", say("스레드"), near.threads.map(thread)),
            MatchGroup("projects", say("프로젝트"), near.projects.map(project)),
            MatchGroup("commands", say("바로 가기"), asked.map(command) + set.map(setting)),
            MatchGroup("results", say("결과"), results.filter { $0.kind == .plop && $0.memo == nil }.map(result)),
            MatchGroup("talks", say("나눈 대화"), results.filter { $0.kind == .talk }.map(result)),
            MatchGroup("memos", say("메모"), near.memos.map(memo) + results.filter { $0.memo != nil }.map(result)),
            MatchGroup("auto", say("자동화"), near.bookings.map(booking) + near.addons.map(addon)),
            MatchGroup("files", say("파일"), results.filter { $0.kind == .file || $0.kind == .photo }.map(result)),
            MatchGroup("outside", say("다른 앱에서 하던 대화"), search.outside.map(outside)),
        ].compactMap(\.self)
    }

    /// 아직 아무것도 치지 않았을 때.
    static func idle(_ recent: [String], commands: [Command], others: [Outside]) -> [MatchGroup] {
        [
            MatchGroup("recent", say("최근에 찾은 말"), recent.map { Match(id: "recent:\($0)", title: $0, look: .icon(.history), deed: .type($0)) }),
            MatchGroup("commands", say("바로 가기"), commands.prefix(Command.front).map(command)),
            MatchGroup("outside", say("다른 앱에서 하던 대화"), others.map(outside)),
        ].compactMap(\.self)
    }

    static func thread(_ row: Bench) -> Match {
        Match(id: "thread:\(row.id)", title: row.title, model: row.worker?.named, sub: row.project, look: .icon(.talk), deed: .go(.thread(row.id)))
    }

    /// 작은 글은 지금 하는 일, 없으면 마지막에 한 일.
    static func project(_ one: Project) -> Match {
        let now = one.threads.first { $0.mark == .mine || $0.mark == .working } ?? one.threads.max { ($0.updated ?? .distantPast) < ($1.updated ?? .distantPast) }
        return Match(id: "project:\(one.name)", title: one.name, sub: now?.title, look: .project(one.name), deed: .go(.room(one.name)))
    }

    static func memo(_ memo: Memo) -> Match {
        Match(id: "memo:\(memo.id)", title: memo.title, sub: memo.from, look: .icon(.text), deed: .go(.memo(memo.id)))
    }

    static func booking(_ one: Booking) -> Match {
        Match(
            id: "booking:\(one.id)", title: one.title, sub: [say("예약"), one.when].filter { !$0.isEmpty }.joined(separator: " · "),
            look: .icon(.auto), deed: .go(.booking(one.id)))
    }

    static func addon(_ one: Addon) -> Match {
        Match(id: "addon:\(one.id)", title: one.name, sub: say("내 기능"), look: .icon(.auto), deed: .go(.addon(one.id)))
    }

    static func command(_ one: Command) -> Match {
        Match(id: "command:\(one.title)", title: one.title, look: .icon(one.icon), deed: one.deed)
    }

    static func setting(_ item: SettingItem) -> Match {
        Match(id: "setting:\(item.title)", title: item.title, sub: say("설정 › \(item.place.settingTitle)"), look: .icon(item.place.settingIcon), deed: .go(item.place))
    }

    static func result(_ one: Found) -> Match {
        let place: Place? =
            switch one.kind {
            case .talk: one.thread.map { .thread($0, at: one.talk.map { "talk:\($0)" }) }
            case .file, .photo: one.show.map { .show($0) }
            case .plop, .note: one.memo.map { .memo($0) } ?? one.job.map { .result($0) }
            }
        let icon: Icon =
            switch one.kind {
            case .talk: .talk
            case .file, .photo: Taste.isMac ? .cube : .file
            case .plop, .note: one.memo == nil ? (Taste.isMac ? .tray : .done) : (Taste.isMac ? .memo : .text)
            }
        return Match(
            id: one.id, title: one.title, model: one.worker?.codex.map(codex), sub: Taste.isMac ? beside(one) : under(one), note: one.at.map { Moment.ago($0) },
            look: .icon(icon), deed: .go(place ?? .record), side: one.project ?? one.note?.project)
    }

    /// 색 점이 없는 줄은 모델 앞에 이름도 적는다.
    static func codex(_ model: String) -> String { "\(AI.codex.name) · \(model)" }

    /// 적은 글이 그대로 이름인 메모는 같은 말을 두 번 적지 않는다.
    private static func beside(_ one: Found) -> String? { one.line == one.title ? nil : one.line }

    /// 아이폰은 오른쪽에 때를 적지 않는다. 대화는 언제였는지, 끝난 일은 어느 프로젝트의 것이고 언제 끝났는지를 작은 글로.
    private static func under(_ one: Found) -> String? {
        switch one.kind {
        case .talk: one.at.map { Moment.stamp($0) } ?? one.line
        case .plop where one.memo == nil: [one.project, one.at.map { Moment.date($0) }].compactMap(\.self).joined(separator: " · ")
        case .plop, .note: one.note?.from ?? one.line
        case .file, .photo: one.project ?? one.line
        }
    }

    static func outside(_ one: Outside) -> Match {
        Match(id: "outside:\(one.engine):\(one.id)", title: one.title, sub: one.folder, note: one.at.map { Moment.ago($0) }, look: .engine(one.ai), deed: .bring(one))
    }
}
