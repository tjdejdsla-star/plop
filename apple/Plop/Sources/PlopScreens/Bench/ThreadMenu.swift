import PlopData
import PlopDesign
import PlopStore
import SwiftUI

/// 목록에서 지금 손대고 있는 줄과 고른 줄들.
@Observable final class Hand {
    enum Deed { case rename, move, later }

    private var row: Int?
    private var deed: Deed?
    /// 여러 개 고르는 중이면 고른 것들. 아니면 nil.
    var picked: Set<Int>?

    func take(_ row: Int, _ deed: Deed) { (self.row, self.deed) = (row, deed) }
    func drop() { (row, deed) = (nil, nil) }
    func holds(_ row: Int, _ deed: Deed) -> Bool { self.row == row && self.deed == deed }

    func holding(_ row: Int, _ deed: Deed) -> Binding<Bool> {
        Binding { self.holds(row, deed) } set: { on in if on { self.take(row, deed) } else if self.holds(row, deed) { self.drop() } }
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

    var groups: [[MenuItem]] {
        [
            [
                MenuItem(row.isPinned ? say("고정 풀기") : say("고정"), row.isPinned ? .unpin : .pin) { plop.pin(thread: row.id, !row.isPinned) },
                MenuItem(say("이름 바꾸기"), .rename) { hand.take(row.id, .rename) },
                MenuItem(say("프로젝트로 옮기기"), .move) { hand.take(row.id, .move) },
            ] + later,
            [MenuItem(say("여러 개 고르기"), .check) { hand.picked = [row.id] }],
            [
                MenuItem(say("보관"), .archive) { plop.archive(threads: [row.id]) },
                MenuItem(say("지우기"), .trash) { plop.delete(threads: [row.id]) },
            ],
        ]
    }

    /// 내 차례에서 잠깐 내려 두는 것이라, 내 차례이거나 이미 내려 둔 줄에만 있다.
    private var later: [MenuItem] {
        switch row.phase {
        case .mine: [MenuItem(say("나중에 보기"), .history) { hand.take(row.id, .later) }]
        case .later: [MenuItem(say("지금 보기"), .history) { plop.later(thread: row.id, until: nil) }]
        default: []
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

/// 언제 다시 볼지.
struct LaterMenu: View {
    let pick: (Date) -> Void
    @State private var times = Later.times()

    var body: some View {
        MenuList(times.map { time in MenuItem(time.name, sub: Moment.next(time.at)) { pick(time.at) } })
    }

    struct Later {
        var name: String
        var at: Date

        static func times(_ now: Date = .now) -> [Later] {
            let calendar = Calendar.current
            func at(_ days: Int, _ hour: Int) -> Date? {
                calendar.date(byAdding: .day, value: days, to: now).flatMap { calendar.date(bySettingHour: hour, minute: 0, second: 0, of: $0) }
            }
            // 다음에 오는 월요일
            let monday = calendar.nextDate(after: now, matching: DateComponents(hour: 9, weekday: 2), matchingPolicy: .nextTime)
            let evening = at(0, 19).flatMap { $0 > now.addingTimeInterval(3600) ? $0 : nil }
            return [
                calendar.date(byAdding: .hour, value: 1, to: now).map { Later(name: say("한 시간 뒤"), at: $0) },
                evening.map { Later(name: say("오늘 저녁"), at: $0) },
                at(1, 9).map { Later(name: say("내일 아침"), at: $0) },
                monday.map { Later(name: say("다음 월요일"), at: $0) },
            ].compactMap(\.self)
        }
    }
}
