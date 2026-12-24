import PlopDesign
import SwiftUI

/// 줄을 누르면 열리고, 스위치는 따로 눌리는 줄. 켜고 끌 수 없는 것은 스위치 자리에 "멈춤".
struct KnobRow: View {
    private let title: String
    private let sub: String?
    private let chosen: Bool
    private let on: Binding<Bool>?
    private let isBusy: Bool
    private let opens: Bool
    private let action: () -> Void
    @Environment(\.rowKnobSide) private var side

    init(
        _ title: String, sub: String?, chosen: Bool, _ on: Binding<Bool>?, isBusy: Bool = false, opens: Bool = true, action: @escaping () -> Void
    ) {
        self.title = title
        self.sub = sub
        self.chosen = chosen
        self.on = on
        self.isBusy = isBusy
        self.opens = opens
        self.action = action
    }

    var body: some View {
        Row(title, sub: sub, chosen: chosen, opens: opens, action: action) {
            EmptyView()
        } tail: {
            if isBusy { if isMac { PlopDesign.Mark.running } else { BusyDot() } }
            // 줄도 단추라, 그 안에 넣은 스위치는 화면 읽기에 나오지 않는다. 자리만 비우고 위에 얹는다
            if on == nil { Text(say("멈춤")).type(.value).foregroundStyle(Tone.faint) } else { Color.clear.frame(width: pick(34, 46), height: 1) }
        }
        .overlay(alignment: .trailing) { if let on { Knob(title, on).padding(.trailing, side + (opens ? pick(17, 23) : 0)) } }
    }
}

/// 기능이 도는 중이거나 짜는 중. 돌지 않는 점 하나.
struct BusyDot: View {
    var body: some View {
        Circle().fill(Tone.muted).overlay { Sheen() }
            .frame(width: 7, height: 7)
            .accessibilityElement()
            .accessibilityLabel(say("하는 중"))
    }
}

extension EnvironmentValues {
    /// 줄의 오른쪽 여백. 스위치를 줄의 끝과 맞춘다.
    @Entry var rowKnobSide = Space.row
}
