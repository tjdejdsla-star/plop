import PlopData
import PlopDesign
import PlopStore
import SwiftUI

/// 저절로 하는 일: 정한 때에 하는 예약, 내가 붙인 기능, 밖에서 생긴 일을 지켜보기.
public struct AutoView: View {
    /// 칸의 차례.
    private static let parts: [Place.Auto] = [.bookings, .addons, .signals]

    @State private var part: Place.Auto
    @AppStorage("auto.calendar") private var isCalendar = false
    @Environment(Plop.self) private var plop
    @Environment(\.go) private var go

    public init(_ part: Place.Auto) { _part = State(initialValue: part) }

    public var body: some View {
        Leaf(say("자동화")) {
            Column {
                Chooser($part, Self.parts.map { Choice($0, $0.name) }).padding(.top, -Space.small)
                content.padding(.bottom, pick(0, 40)).id(part).transition(.opacity)
            }
            .animation(Move.small, value: part)
            .onChange(of: part, initial: true) { Place.Auto.last = part }
            .bottomBar { AskBar() }
        } tail: {
            switch part {
            case .bookings:
                BarMenu(.dots, say("더 보기")) {
                    [[
                        MenuItem(say("새 예약"), .plus) { go(.booking(nil)) },
                        MenuItem(isCalendar ? say("카드로 보기") : say("달력으로 보기"), isCalendar ? .grid : .calendar) { isCalendar.toggle() },
                    ]]
                }
            case .addons:
                if Taste.isMac { BarButton(.plus, say("기능 붙이기")) { go(.plan(PlanView.new)) } }
            case .signals: EmptyView()
            }
        }
    }

    @ViewBuilder private var content: some View {
        switch part {
        case .bookings: BookingList(isCalendar: isCalendar)
        case .signals: SignalList()
        case .addons: AddonList()
        }
    }
}

extension Place.Auto {
    /// 마지막으로 보던 칸. 서랍에서 다시 열면 거기부터.
    static var last: Self {
        get { UserDefaults.standard.string(forKey: "auto.part").flatMap(Self.init) ?? .bookings }
        set { UserDefaults.standard.set(newValue.rawValue, forKey: "auto.part") }
    }

    var name: String {
        switch self {
        case .bookings: say("예약")
        case .signals: say("지켜보기")
        case .addons: say("내 기능")
        }
    }
}

/// 큰 화면들 아래에 늘 있는 쓰는 칸. 보낸 말이 스레드가 되면 그리로 간다.
struct AskBar: View {
    var project: String?
    @State private var sent: Line?
    @Environment(Plop.self) private var plop
    @Environment(\.go) private var go

    var body: some View {
        WriteBar(.new(project: project), say("메시지 입력")) { sent = $0 }
            .onChange(of: sent.flatMap { plop.landed[$0.id] }) { _, thread in
                guard let thread else { return }
                sent = nil
                go(.thread(thread))
            }
    }
}
