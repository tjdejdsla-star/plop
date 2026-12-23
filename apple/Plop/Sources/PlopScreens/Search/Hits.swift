import Foundation
import PlopData
import PlopDesign
import PlopStore

/// 찾은 것 하나. 어디서 왔든 같은 꼴로 놓고, 화살표가 이것을 하나씩 짚는다.
struct Hit: Identifiable, Equatable {
    enum Look: Equatable { case mark(PlopDesign.Mark?), icon(Icon), photo(Media, Icon), engine(AI) }
    enum Deed: Equatable {
        case go(Place)
        /// 다른 앱의 대화를 스레드로 가져온다.
        case bring(Outside)
        /// 찾는 칸에 그 말을 넣는다.
        case type(String)
        /// 찾은 것이 없으면 그 말로 바로 맡긴다.
        case ask(String)
    }

    let id: String
    let title: String
    var sub: String?
    var note: String?
    let look: Look
    let deed: Deed
}

/// 같은 갈래의 묶음.
struct HitGroup: Identifiable, Equatable {
    /// 접었을 때 보이는 줄 수.
    static let short = 5

    let id: String
    let title: String
    let hits: [Hit]

    init?(_ id: String, _ title: String, _ hits: [Hit]) {
        guard !hits.isEmpty else { return nil }
        self.id = id
        self.title = title
        self.hits = hits
    }

    func shown(_ open: Set<String>) -> ArraySlice<Hit> { open.contains(id) ? hits[...] : hits.prefix(Self.short) }
}

/// 이름으로 바로 가는 자리. 메뉴에 있는 것을 말로 부른다.
struct Command {
    let place: Place
    let title: String
    let icon: Icon
    let hay: Sift.Hay

    init(_ place: Place, _ title: String, _ icon: Icon, _ words: String = "") {
        self.place = place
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
            Command(.record, say("지난 대화"), .history, say("기록 대화 이어서")),
            Command(.booking(nil), say("새 자동화"), .auto, say("예약 반복 알람 매일")),
            Command(.home, say("첫 화면"), .plop, say("홈 처음")),
            Command(.bench, say("작업실"), .work, say("스레드 목록")),
            Command(.projects, say("프로젝트"), .project, say("폴더")),
            Command(.memos, say("메모"), .memo, say("적어 둔 것 노트")),
            Command(.made, say("만든 것"), .made, say("결과 파일 그림")),
            Command(.auto(.bookings), say("자동화"), .auto, say("예약 반복")),
            Command(.archive, say("보관함"), .archive, say("보관한 스레드")),
            Command(.pair, say("아이폰 잇기"), .phone, say("연결 기기 큐알")),
        ]
    }
}

/// 가게가 찾은 것을 화면의 묶음으로.
enum Hits {
    static func found(_ search: Search, commands: [Command], settings: [SettingItem]) -> [HitGroup] {
        let near = search.place == nil ? search.near : Search.Near()
        let text = search.text.trimmingCharacters(in: .whitespacesAndNewlines)
        let sift = search.place == nil ? Sift(text) : nil
        let asked = commands.filter { sift?.finds($0.hay) ?? false }
        let set = search.place == nil ? SettingItem.find(text, in: settings) : []
        return [
            HitGroup("threads", say("스레드"), near.threads.map(thread)),
            HitGroup("projects", say("프로젝트"), near.projects.map(project)),
            HitGroup("commands", say("바로 가기"), asked.map(command) + set.map(setting)),
            HitGroup("results", say("결과"), search.results.filter { $0.kind == .plop && $0.memo == nil }.map(result)),
            HitGroup("talks", say("나눈 대화"), search.results.filter { $0.kind == .talk }.map(result)),
            HitGroup("memos", say("메모"), near.memos.map(memo) + search.results.filter { $0.memo != nil }.map(result)),
            HitGroup("auto", say("자동화"), near.bookings.map(booking)),
            HitGroup("files", say("파일"), search.results.filter { $0.kind == .file || $0.kind == .photo }.map(result)),
            HitGroup("outside", say("다른 앱에서 하던 대화"), search.outside.map(outside)),
        ].compactMap(\.self)
    }

    /// 아직 아무것도 치지 않았을 때.
    static func idle(_ recent: [String], commands: [Command], others: [Outside]) -> [HitGroup] {
        [
            HitGroup("recent", say("최근에 찾은 말"), recent.map { Hit(id: "recent:\($0)", title: $0, look: .icon(.history), deed: .type($0)) }),
            HitGroup("commands", say("바로 가기"), commands.prefix(Command.front).map(command)),
            HitGroup("outside", say("다른 앱에서 하던 대화"), others.map(outside)),
        ].compactMap(\.self)
    }

    private static func thread(_ row: Bench) -> Hit {
        let sub = [row.project, row.line].compactMap(\.self).joined(separator: " · ")
        return Hit(
            id: "thread:\(row.id)", title: row.title, sub: sub.isEmpty ? nil : sub, note: row.updated.map { Moment.ago($0) }, look: .mark(row.phase.mark.sign),
            deed: .go(.thread(row.id)))
    }

    private static func project(_ one: Project) -> Hit {
        Hit(id: "project:\(one.name)", title: one.name, sub: one.about, look: .icon(.folder), deed: .go(.room(one.name)))
    }

    private static func memo(_ memo: Memo) -> Hit {
        Hit(id: "memo:\(memo.id)", title: memo.title, sub: memo.note, look: .icon(.memo), deed: .go(.memo(memo.id)))
    }

    private static func booking(_ one: Booking) -> Hit {
        Hit(id: "booking:\(one.id)", title: one.title, look: .icon(.auto), deed: .go(.booking(one.id)))
    }

    private static func command(_ one: Command) -> Hit {
        Hit(id: "command:\(one.title)", title: one.title, look: .icon(one.icon), deed: .go(one.place))
    }

    private static func setting(_ item: SettingItem) -> Hit {
        Hit(id: "setting:\(item.title)", title: item.title, sub: say("설정 › \(item.place.settingTitle)"), look: .icon(item.place.settingIcon), deed: .go(item.place))
    }

    private static func result(_ one: Found) -> Hit {
        let place: Place? =
            switch one.kind {
            case .talk: one.thread.map { .thread($0, at: one.talk.map { "talk:\($0)" }) }
            case .file, .photo: one.show.map { .show($0) }
            case .plop, .note: one.memo.map { .memo($0) } ?? one.job.map { .result($0) }
            }
        let icon: Icon =
            switch one.kind {
            case .talk: .talk
            case .file, .photo: FileKind(one.title).icon
            case .plop, .note: one.memo == nil ? .tray : .memo
            }
        return Hit(
            id: one.id, title: one.title, sub: one.line, note: one.at.map { Moment.ago($0) }, look: one.thumb.map { .photo($0, icon) } ?? .icon(icon),
            deed: .go(place ?? .record))
    }

    private static func outside(_ one: Outside) -> Hit {
        Hit(id: "outside:\(one.engine):\(one.id)", title: one.title, sub: one.folder, note: one.at.map { Moment.ago($0) }, look: .engine(one.ai), deed: .bring(one))
    }
}
