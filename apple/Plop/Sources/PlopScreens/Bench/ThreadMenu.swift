import PlopData
import PlopDesign
import PlopStore
import SwiftUI

/// 목록에서 지금 손대고 있는 줄과 고른 줄들.
@Observable final class Hand {
    /// 줄에 바로 하지 않고 한 번 더 고르거나 적어야 하는 것.
    enum Deed { case rename, move, later, note, level }

    private var row: Int?
    private var deed: Deed?
    /// 여러 개 고르는 중이면 고른 것들. 아니면 nil.
    var picked: Set<Int>?

    func take(_ row: Int, _ deed: Deed) { (self.row, self.deed) = (row, deed) }
    func drop() { (row, deed) = (nil, nil) }
    func deed(on row: Int) -> Deed? { self.row == row ? deed : nil }

    /// 줄 옆에 판을 띄우는 것이면 참. 이름은 판이 아니라 그 줄에서 바꾼다.
    func isOpen(on row: Int) -> Binding<Bool> {
        Binding { self.deed(on: row).map { $0 != .rename } ?? false } set: { if !$0, self.row == row { self.drop() } }
    }

    func toggle(_ row: Int) {
        if picked?.remove(row) == nil { picked?.insert(row) }
    }
}

/// 스레드 줄의 메뉴.
struct ThreadMenu {
    let row: Bench
    let plop: Plop
    let hand: Hand
    let apart: Go?
    /// 여러 개를 함께 고를 수 있는 목록이면 참.
    var picks = true

    var groups: [[MenuItem]] { isShort ? [[pin(say("고정"), say("고정 해제"))]] : [look, change, away, more] }

    /// 아이폰 작업실의 줄에서는 고정만 한다. 나머지는 스레드 화면과 프로젝트 목록에 있다.
    private var isShort: Bool { !isMac && picks && !Novel.menus.isIn }

    /// 아이폰에서 줄을 밀면 나오는 것.
    var slides: [SlideAct] {
        [
            SlideAct(row.isPinned ? say("고정 해제") : say("고정"), row.isPinned ? .unpin : .pin) { plop.pin(thread: row.id, !row.isPinned) },
        ] + (!picks || Novel.menus.isIn ? [
            SlideAct(say("보관"), .archive) { plop.archive(threads: [row.id]) },
            SlideAct(say("삭제"), .trash, isDanger: true) { plop.delete(threads: [row.id]) },
        ] : [])
    }

    private var look: [MenuItem] {
        [pin(say("맨 위에 고정"), say("고정 풀기"))] + unread + [quiet]
    }

    private func pin(_ on: String, _ off: String) -> MenuItem {
        MenuItem(row.isPinned ? off : on, row.isPinned ? .unpin : .pin) { plop.pin(thread: row.id, !row.isPinned) }
    }

    private var change: [MenuItem] {
        [
            MenuItem(say("다른 프로젝트로"), .move, under: projects),
            MenuItem(say("이름 바꾸기"), .rename) { hand.take(row.id, .rename) },
            MenuItem(say("메모 남기기"), .memo) { hand.take(row.id, .note) },
            MenuItem(say("권한"), .shield, under: LevelMenu.items(.thread(row.id), plop)),
        ]
    }

    /// 한 겹 안에는 열 개까지. 더 있으면 모두 나오는 판을 연다.
    private var projects: [[MenuItem]] {
        let names = plop.projects.cards.value?.map(\.name) ?? []
        return [
            names.prefix(10).map { name in MenuItem(name, chosen: name == row.project) { plop.move(thread: row.id, to: name) } }
                + (names.count > 10 ? [MenuItem(say("더 보기"), .dots) { hand.take(row.id, .move) }] : []),
            [MenuItem(say("그 밖의 일(프로젝트 없음)"), chosen: row.project == nil) { plop.move(thread: row.id, to: nil) }],
        ]
    }

    private var away: [MenuItem] {
        [
            MenuItem(say("보관"), .archive) { plop.archive(threads: [row.id]) },
            MenuItem(say("지우기"), .trash, isDanger: true) { plop.delete(threads: [row.id]) },
        ]
    }

    private var more: [MenuItem] {
        (Novel.menus.isIn ? later : []) + (picks && Novel.menus.isIn ? [MenuItem(say("여러 개 고르기"), .check) { hand.picked = [row.id] }] : [])
            + (apart.map { apart in [MenuItem(say("새 창에서 열기"), .open) { apart(.thread(row.id)) }] } ?? [])
    }

    private var unread: [MenuItem] {
        switch row.phase {
        case .done: [MenuItem(say("안 읽음으로"), .unread) { plop.unseen(thread: row.id) }]
        case .fresh: [MenuItem(say("읽음으로"), .check) { plop.seen(thread: row.id) }]
        default: []
        }
    }

    /// 내 차례에서 잠깐 내려 두는 것이라, 내 차례이거나 이미 내려 둔 줄에만 있다.
    private var later: [MenuItem] {
        switch row.phase {
        case .mine: [MenuItem(say("나중에 하기"), .history) { hand.take(row.id, .later) }]
        case .later: [MenuItem(say("지금 하기"), .history) { plop.later(thread: row.id, until: nil) }]
        default: []
        }
    }

    /// 조용히 해도 내 차례는 알린다.
    private var quiet: MenuItem {
        let isMuted = plop.settings.notice?.mutedThreads.contains(row.id) ?? false
        return MenuItem(isMuted ? say("알림 다시 받기") : say("알림 조용히"), isMuted ? .bell : .mute) { plop.mute(thread: row.id, !isMuted) }
    }
}

/// 줄 옆에 뜨는 판.
struct ThreadPanel: View {
    let row: Bench
    let deed: Hand.Deed?
    @Environment(Plop.self) private var plop

    var body: some View {
        switch deed {
        case .move: ProjectMenu(now: row.project) { plop.move(thread: row.id, to: $0) }
        case .later: LaterMenu { plop.later(thread: row.id, until: $0) }
        case .note: NotePanel(thread: row.id)
        case .level: LevelMenu(reach: .thread(row.id))
        case .rename, nil: EmptyView()
        }
    }
}

/// 어느 프로젝트로 옮길지.
struct ProjectMenu: View {
    let now: String?
    let move: (String?) -> Void
    @Environment(Plop.self) private var plop

    var body: some View {
        let names = plop.projects.cards.value?.map(\.name) ?? []
        MenuList(
            names.map { name in MenuItem(name, .folder, chosen: name == now) { move(name) } },
            [MenuItem(say("프로젝트 없음"), .none, chosen: now == nil) { move(nil) }])
            .task { await plop.projects.cards.watch() }
    }
}

/// 이 스레드나 프로젝트의 일만 다른 단계로. 따로 정하지 않으면 전체를 따른다.
struct LevelMenu: View {
    let reach: API.Reach
    @Environment(Plop.self) private var plop

    var body: some View {
        MenuList(Self.items(reach, plop)).task { await plop.settings.permission.watch() }
    }

    static func items(_ reach: API.Reach, _ plop: Plop) -> [[MenuItem]] {
        let permission = plop.settings.permission.value
        let now = permission?.level(for: reach)
        return [
            [MenuItem(say("전체를 따르기"), .none, sub: permission?.level.name, chosen: now == nil) { plop.set(level: nil, for: reach) }],
            Level.allCases.map { level in MenuItem(level.name, sub: level.line, chosen: level == now) { plop.set(level: level, for: reach) } },
        ]
    }
}

extension Permission {
    /// 그 자리에 따로 정해 둔 단계.
    func level(for reach: API.Reach) -> Level? {
        switch reach {
        case .everywhere: level
        case .project(let name): projects[name]
        case .thread(let id): threads[id]
        case .engine(let id): engines[id]
        case .job: nil
        }
    }
}

/// 다음 일에 함께 읽힐 말.
struct NotePanel: View {
    let thread: Int
    @Environment(Plop.self) private var plop
    @Environment(\.closePopup) private var close
    @State private var text = ""
    @State private var old = ""
    @State private var focus = false

    var body: some View {
        VStack(alignment: .leading, spacing: Space.medium) {
            Editor($text, say("이 스레드에서 늘 지킬 것을 적어 두세요"), lines: 3...8, step: .row, focus: $focus, send: save)
            HStack {
                Text(say("다음 일부터 AI 가 함께 읽어요")).type(.sub).foregroundStyle(Tone.faint)
                Spacer(minLength: Space.small)
                GlassButton(say("남기기"), nil, .main, size: .small, action: save).disabled(text == old)
            }
        }
        .padding(Space.large)
        .frame(width: 320)
        .task {
            let chat = plop.threads.open(thread)
            await chat.know()
            old = chat.chat?.note ?? ""
            text = old
            focus = true
        }
    }

    private func save() {
        plop.note(thread: thread, text.trimmingCharacters(in: .whitespacesAndNewlines))
        close()
    }
}

/// 언제 다시 볼지. 자주 고르는 때와 날짜 고르기.
struct LaterMenu: View {
    let pick: (Date) -> Void
    @Environment(\.closePopup) private var close
    @State private var times = Self.times()
    @State private var isPicking = false
    @State private var day = Calendar.current.date(byAdding: .day, value: 1, to: .now) ?? .now

    var body: some View {
        Panel {
            ForEach(times, id: \.at) { time in PanelRow(time.name, note: Moment.time(time.at)) { choose(time.at) } }
            PanelLine()
            PanelRow(say("날짜 고르기"), chosen: isPicking) { withAnimation(Move.small) { isPicking.toggle() } }
            if isPicking {
                VStack(spacing: Space.small) {
                    DatePicker(say("날짜 고르기"), selection: $day, in: Date.now..., displayedComponents: [.date, .hourAndMinute])
                        .labelsHidden()
                        .datePickerStyle(.compact)
                    GlassButton(say("이때 다시 보기"), nil, .main, size: .small, wide: true) { choose(day) }
                }
                .padding(10)
            }
        }
    }

    private func choose(_ date: Date) {
        pick(date)
        close()
    }

    struct Time {
        var name: String
        var at: Date
    }

    static func times(_ now: Date = .now) -> [Time] {
        let calendar = Calendar.current
        func at(_ days: Int, _ hour: Int) -> Date? {
            calendar.date(byAdding: .day, value: days, to: now).flatMap { calendar.date(bySettingHour: hour, minute: 0, second: 0, of: $0) }
        }
        // 다음에 오는 월요일
        let monday = calendar.nextDate(after: now, matching: DateComponents(hour: 9, weekday: 2), matchingPolicy: .nextTime)
        let evening = at(0, 19).flatMap { $0 > now.addingTimeInterval(3600) ? $0 : nil }
        return [
            calendar.date(byAdding: .hour, value: 1, to: now).map { Time(name: say("한 시간 뒤"), at: $0) },
            evening.map { Time(name: say("오늘 저녁"), at: $0) },
            at(1, 9).map { Time(name: say("내일 아침"), at: $0) },
            monday.map { Time(name: say("다음 월요일"), at: $0) },
        ].compactMap(\.self)
    }
}
