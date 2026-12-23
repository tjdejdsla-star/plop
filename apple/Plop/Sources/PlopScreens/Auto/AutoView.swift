import PlopDesign
import PlopStore
import SwiftUI

/// 저절로 하는 일: 정한 때에 하는 예약, 밖에서 생긴 일을 지켜보기, 내가 붙인 기능.
public struct AutoView: View {
    @State private var part: Place.Auto
    @AppStorage("auto.calendar") private var isCalendar = false
    @Environment(Plop.self) private var plop
    @Environment(\.go) private var go

    public init(_ part: Place.Auto) { _part = State(initialValue: part) }

    public var body: some View {
        Leaf(say("자동화")) {
            content.id(part).topBar { head }
        } tail: {
            if part == .bookings {
                if !plop.auto.bookings.isEmpty {
                    BarButton(isCalendar ? .steps : .calendar, isCalendar ? say("목록으로 보기") : say("달력으로 보기")) { isCalendar.toggle() }
                }
                BarButton(.plus, say("새 예약")) { go(.booking(nil)) }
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

    private var head: some View {
        Chooser($part, Place.Auto.allCases.map { Choice($0, $0.name) })
            .frame(maxWidth: Extent.home, alignment: .leading)
            .padding(.horizontal, Space.side)
            .padding(.vertical, 6)
    }
}

extension Place.Auto {
    var name: String {
        switch self {
        case .bookings: say("예약")
        case .signals: say("지켜보기")
        case .addons: say("내 기능")
        }
    }
}

/// 이름과 값 한 줄. 예약과 기능의 자세한 것을 적는다.
struct AutoFact: View {
    private let name: String
    private let text: String

    init?(_ name: String, _ text: String?) {
        guard let text else { return nil }
        (self.name, self.text) = (name, text)
    }

    var body: some View {
        HStack(alignment: .firstTextBaseline, spacing: Space.medium) {
            Text(name).type(.sub).foregroundStyle(Tone.faint).frame(width: pick(76, 84), alignment: .leading)
            Text(text).type(.sub).foregroundStyle(Tone.text).frame(maxWidth: .infinity, alignment: .leading)
        }
        .accessibilityElement(children: .combine)
    }
}

/// 줄을 누르면 열리고, 끝의 스위치는 따로 눌리는 줄.
struct KnobRow<Lead: View>: View {
    private let title: String
    private let sub: String?
    private let chosen: Bool
    @Binding private var on: Bool
    private let action: () -> Void
    private let lead: Lead

    init(
        _ title: String, sub: String?, chosen: Bool = false, _ on: Binding<Bool>, action: @escaping () -> Void,
        @ViewBuilder lead: () -> Lead
    ) {
        self.title = title
        self.sub = sub
        self.chosen = chosen
        _on = on
        self.action = action
        self.lead = lead()
    }

    var body: some View {
        // 줄도 단추라, 그 안에 넣은 스위치는 화면 읽기에 나오지 않는다. 자리만 비우고 위에 얹는다
        Row(title, sub: sub, chosen: chosen, action: action) { lead } tail: { Color.clear.frame(width: pick(42, 54), height: 1) }
            .overlay(alignment: .trailing) { Knob(title, $on).padding(.trailing, Space.medium) }
    }
}
