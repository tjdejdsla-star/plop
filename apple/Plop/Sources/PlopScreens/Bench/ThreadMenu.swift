import PlopData
import PlopDesign
import PlopStore
import SwiftUI

/// 목록에서 지금 손대고 있는 줄과 고른 줄들.
@Observable final class Hand {
    private var row: Int?
    private var deed: ThreadDeed.Kind?
    /// 여러 개 고르는 중이면 고른 것들. 아니면 nil.
    var picked: Set<Int>?

    func take(_ row: Int, _ deed: ThreadDeed.Kind) { (self.row, self.deed) = (row, deed) }
    func drop() { (row, deed) = (nil, nil) }
    func deed(on row: Int) -> ThreadDeed.Kind? { self.row == row ? deed : nil }

    /// 줄 옆에 판을 띄우는 것이면 참. 이름은 판이 아니라 그 줄에서 바꾼다.
    func isOpen(on row: Int) -> Binding<Bool> {
        Binding { self.deed(on: row).map { $0 != .rename } ?? false } set: { if !$0, self.row == row { self.drop() } }
    }

    func toggle(_ row: Int) {
        if picked?.remove(row) == nil { picked?.insert(row) }
    }
}

extension View {
    /// 스레드 줄을 길게 누르거나 오른쪽으로 누르면 뜨는 메뉴와, 거기서 고른 뒤에 한 번 더 묻는 창.
    func threadMenu(_ row: Bench, _ hand: Hand, picks: Bool = false) -> some View { modifier(ThreadHold(row: row, hand: hand, picks: picks)) }
}

private struct ThreadHold: ViewModifier {
    let row: Bench
    let hand: Hand
    let picks: Bool
    @Environment(Plop.self) private var plop
    @Environment(\.apart) private var apart

    func body(content: Content) -> some View {
        content
            .heldMenu { ThreadMenu(row: row, plop: plop, hand: hand, apart: apart, picks: picks).groups }
            .background {
                if let deed = hand.deed(on: row.id) {
                    ThreadDeed(kind: deed, thread: row.id, title: row.title, job: row.job, close: hand.drop).id(deed)
                }
            }
            .onAppear {
                // 메뉴는 열릴 때 한 번 지어진다. 그 뒤에 온 것은 보이지 않는다
                plop.projects.cards.know()
                plop.settings.permission.know()
            }
    }
}

/// 스레드 줄의 메뉴.
struct ThreadMenu {
    let row: Bench
    let plop: Plop
    let hand: Hand
    let apart: Go?
    /// 여러 개를 함께 고를 수 있는 목록이면 참.
    var picks = false

    var groups: [[MenuItem]] { [look, change, away, more] }

    /// 아이폰에서 줄을 밀면 나오는 것. 손이 미끄러지기 쉬워 지우는 것은 늘 한 번 묻는다.
    var slides: [SlideAct] {
        [
            SlideAct(row.isPinned ? say("고정 해제") : say("고정"), row.isPinned ? .unpin : .pin) { plop.pin(thread: row.id, !row.isPinned) },
            SlideAct(say("보관"), .archive) { plop.archive(threads: [row.id]) },
            SlideAct(say("삭제"), .trash, isDanger: true) { hand.take(row.id, .delete) },
        ]
    }

    private var look: [MenuItem] {
        [
            MenuItem(row.isPinned ? say("고정 풀기") : say("맨 위에 고정"), row.isPinned ? .unpin : .pin) { plop.pin(thread: row.id, !row.isPinned) },
            row.phase == .fresh
                ? MenuItem(say("읽음으로"), .check) { plop.seen(thread: row.id) }
                : MenuItem(say("안 읽음으로"), .unread) { plop.unseen(thread: row.id) },
            ThreadLines.quiet(row.id, plop),
        ]
    }

    private var change: [MenuItem] {
        [
            MenuItem(say("다른 프로젝트로"), .move, under: ThreadLines.projects(but: row.project, plop) { plop.move(threads: [row.id], to: $0) }),
            MenuItem(say("이름 바꾸기"), .rename) { hand.take(row.id, .rename) },
            MenuItem(row.note == nil ? say("메모 남기기") : say("메모 고치기"), .memo) { hand.take(row.id, .note) },
            MenuItem(say("권한"), .shield, under: ThreadLines.levels(row.id, plop) { hand.take(row.id, .level($0)) }),
        ]
    }

    private var away: [MenuItem] {
        [
            MenuItem(say("보관"), .archive) { plop.archive(threads: [row.id]) },
            MenuItem(say("지우기"), .trash, isDanger: true) {
                if plop.isAtWork(row.job) { hand.take(row.id, .delete) } else { plop.delete(threads: [row.id]) }
            },
        ]
    }

    private var more: [MenuItem] {
        later + (picks ? [MenuItem(say("여러 개 고르기"), .check) { hand.picked = [row.id] }] : [])
            + (apart.map { apart in [MenuItem(say("새 창에서 열기"), .open) { apart(.thread(row.id)) }] } ?? [])
    }

    /// 내 차례에서 잠깐 내려 두는 것이라, 내 차례이거나 이미 내려 둔 줄에만 있다.
    private var later: [MenuItem] {
        switch row.phase {
        case .mine:
            [MenuItem(say("나중에 하기"), .history, under: ThreadLines.times { plop.later(thread: row.id, until: $0) } other: { hand.take(row.id, .later) })]
        case .later: [MenuItem(say("지금 하기"), .history) { plop.later(thread: row.id, until: nil) }]
        default: []
        }
    }
}

/// 한 겹 더 들어가서 고르는 줄들. 목록의 줄과 스레드의 "…" 이 같은 것을 쓴다.
enum ThreadLines {
    static func projects(but now: String?, _ plop: Plop, move: @escaping (String?) -> Void) -> [[MenuItem]] {
        let names = (plop.projects.cards.value ?? []).map(\.name).filter { $0 != now }.prefix(10)
        return [names.map { name in MenuItem(name) { move(name) } } + (now == nil ? [] : [MenuItem(say("그 밖의 일(프로젝트 없음)")) { move(nil) }])]
    }

    /// 이 스레드의 일만 다른 단계로. 묻지 않고 넓게 하는 두 단계는 켜기 전에 한 번 묻는다.
    static func levels(_ thread: Int, _ plop: Plop, ask: @escaping (Level) -> Void) -> [[MenuItem]] {
        let now = plop.settings.permission.value?.threads[thread]
        let all = Level.allCases.map { level in
            MenuItem(level.name, level == now ? nil : level.icon, chosen: level == now) {
                guard level != now else { return }
                if level >= .auto { ask(level) } else { plop.keep(level: level, thread: thread) }
            }
        }
        return [[MenuItem(say("따로 정하지 않음"), chosen: now == nil) { if now != nil { plop.keep(level: nil, thread: thread) } }] + all]
    }

    /// 조용히 해도 내 차례는 알린다.
    static func quiet(_ thread: Int, _ plop: Plop) -> MenuItem {
        let isMuted = plop.settings.notice?.mutedThreads.contains(thread) == true
        return MenuItem(isMuted ? say("알림 다시 받기") : say("알림 조용히"), isMuted ? .bell : .mute) {
            plop.mute(thread: thread, !isMuted)
            plop.remark(isMuted ? say("이 스레드 알림을 다시 받아요") : say("이 스레드는 내 차례만 알려요"))
        }
    }

    /// 자주 고르는 때와, 달력을 여는 줄.
    static func times(_ pick: @escaping (Date) -> Void, other: @escaping () -> Void) -> [[MenuItem]] {
        [LaterMenu.times().map { time in MenuItem(time.name, sub: Moment.time(time.at)) { pick(time.at) } }, [MenuItem(say("날짜 고르기"), .calendar, action: other)]]
    }
}

extension Plop {
    /// 지우면 함께 멈추는 일이 있나.
    func isAtWork(_ job: Int?) -> Bool { job.map { id in work.going.contains { $0.id == id } } ?? false }

    /// 이 스레드의 권한을 정하고 알린다. 메뉴는 닫히고 없어 말로 해야 안다.
    func keep(level: Level?, thread: Int) {
        set(level: level, for: .thread(thread))
        remark(level.map { say("이 스레드는 \($0.name) 로 해요") } ?? say("이 스레드는 위 범위를 따라요"))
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
