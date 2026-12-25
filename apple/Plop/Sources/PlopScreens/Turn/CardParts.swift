import PlopDesign
import SwiftUI

/// 내 차례 카드와 결과 카드가 함께 쓰는 색. 두 기기에서 같은 자리의 진하기가 서로 다르다.
enum CardInk {
    /// 물음 아래의 풀이.
    static let soft = pick(Tone.text, Tone.muted)
    /// 스레드 이름, 글자만 있는 단추.
    static let mute = pick(Tone.muted, Tone.faint)
    /// 꺾쇠와 아직 누를 수 없는 그림.
    static let dim = pick(Tone.faint, Tone.trace)
    /// 파일 줄과 명령의 판.
    static let fill = pick(Tone.hover, Tone.fill)
    static let edge = pick(Tone.edge, Tone.deep)
    /// 결과 안의 그림과 문서를 두르고 과정의 때를 나누는 선.
    static let line = pick(Tone.rule, Tone.line)
}

/// 카드 안의 작은 글 단추: 명령 보기, 자세히, 바로 가기. 펴고 접는 것이면 `isOpen` 을 준다.
struct Quiet: View {
    private let title: String
    private let icon: Icon?
    private let isOpen: Bool
    private let action: () -> Void
    @Environment(\.thud) private var thud

    init(_ title: String, _ icon: Icon? = nil, isOpen: Bool = false, action: @escaping () -> Void) {
        self.title = title
        self.icon = icon
        self.isOpen = isOpen
        self.action = action
    }

    var body: some View {
        Button { thud(); action() } label: {
            HStack(spacing: 5) {
                Text(title).type(.aside, .medium).multilineTextAlignment(.leading)
                if let icon { Glyph(icon, 9.5, .semibold).rotationEffect(.degrees(isOpen ? 180 : 0)) }
            }
            .foregroundStyle(CardInk.mute)
            .frame(minHeight: 34)
            .contentShape(Rectangle())
        }
        .buttonStyle(DimStyle())
        .accessibilityAddTraits(isOpen ? .isSelected : [])
    }
}

/// 카드 오른쪽 위의 X. 작은 유리 동그라미이고 눌리는 자리는 더 넓다.
struct CloseButton: View {
    private let label: String
    private let action: () -> Void
    @Environment(\.thud) private var thud

    init(_ label: String, action: @escaping () -> Void) {
        self.label = label
        self.action = action
    }

    var body: some View {
        Button { thud(); action() } label: {
            Glyph(.close, 12, .semibold).foregroundStyle(CardInk.mute)
                .frame(width: 28, height: 28)
                .glass(Circle(), interactive: true)
                .frame(width: 44, height: 44)
                .contentShape(Rectangle())
        }
        .buttonStyle(DimStyle())
        .accessibilityLabel(label)
        .tip(label)
        .padding(.vertical, -12)
        .padding(.trailing, -10)
    }
}

/// 네모 판이나 줄을 통째로 누르는 단추. 누르는 동안만 옅어진다.
struct DimStyle: ButtonStyle {
    func makeBody(configuration: Configuration) -> some View { configuration.label.opacity(configuration.isPressed ? 0.6 : 1) }
}
