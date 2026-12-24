import PlopDesign
import SwiftUI

/// 보낸 말풍선 하나의 움직임: 쓰는 칸 쪽에서 떠올라 살짝 넘쳤다 자리 잡는다. 보낸 말이 처음 보이는 곳은 모두 이것을 쓴다.
struct Rising: ViewModifier {
    /// 보낸 때. nil 이거나 이미 지났으면 움직이지 않는다.
    let since: Date?
    @State private var isSettled = false
    @Environment(\.accessibilityReduceMotion) private var calm

    func body(content: Content) -> some View {
        let left = isSettled || calm ? 0 : left
        let far = left * left * left
        content
            .scaleEffect(1 - 0.07 * far, anchor: .bottomTrailing)
            .offset(y: 46 * far)
            .opacity(1 - 0.7 * far)
            .onAppear {
                guard left > 0 else { return }
                withAnimation(.spring(duration: Launch.time * left, bounce: 0.22)) { isSettled = true }
            }
    }

    /// 아직 남은 몫. 1 이면 막 보냈다.
    private var left: Double {
        guard let since else { return 0 }
        return 1 - min(max(Date.now.timeIntervalSince(since) / Launch.time, 0), 1)
    }
}

/// 막 보낸 말과 그때. 움직이는 사이에 본체의 말로 바뀌어도 남은 만큼만 이어서 움직인다.
final class Launch {
    static let time: TimeInterval = 0.5
    private var last: (text: String, at: Date)?

    func mark(_ text: String, _ at: Date) { last = (text, at) }

    func since(_ text: String) -> Date? { last.flatMap { $0.text == text && Date.now.timeIntervalSince($0.at) < Self.time ? $0.at : nil } }
}

extension EnvironmentValues {
    @Entry var launch: Launch?
}

/// 답이 시작되기 전에 그 자리에 놓이는 물방울.
struct WaitBubble: View {
    var body: some View {
        ThinkingDots()
            .frame(minHeight: 20)
            .frame(minWidth: 36, alignment: .leading)
            .padding(.horizontal, TalkSize.side)
            .padding(.vertical, TalkSize.answer)
            .waterPlate()
            .padding(.top, pick(0, -4))
            .padding(.leading, -TalkSize.out)
            .padding(.bottom, pick(0, 8))
            .frame(maxWidth: .infinity, alignment: .leading)
            .transition(.opacity.combined(with: .scale(scale: 0.9, anchor: .leading)))
    }
}
