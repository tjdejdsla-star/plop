#if os(macOS)
import PlopDesign
import SwiftUI

/// 하던 일 위에 뜨는 창의 속: 이름과 닫기, 제 높이만큼 크고 넘치면 구르는 가운데, 아래의 단추 줄.
/// 창의 너비와 판은 앱의 틀(`OverWindow`)이 정한다.
///
///     SheetFrame(say("보낼 곳"), close: close) { … } foot: {
///         Spacer(minLength: 0)
///         DeskPill(say("취소"), isBig: true, action: close)
///     }
public struct SheetFrame<Main: View, Foot: View>: View {
    private let title: String
    private let isBusy: Bool
    private let isWhole: Bool
    private let close: () -> Void
    private let main: Main
    private let foot: Foot
    @State private var tall: CGFloat = 280
    @Environment(\.sheetRoom) private var room

    /// isBusy 인 동안에는 닫히지 않는다. isWhole 이면 속이 스스로 구르고 창의 높이를 다 쓴다(살펴보기, 파일 고치기).
    public init(
        _ title: String, isBusy: Bool = false, isWhole: Bool = false, close: @escaping () -> Void,
        @ViewBuilder main: () -> Main, @ViewBuilder foot: () -> Foot = { EmptyView() }
    ) {
        self.title = title
        self.isBusy = isBusy
        self.isWhole = isWhole
        self.close = close
        self.main = main()
        self.foot = foot()
    }

    public var body: some View {
        VStack(spacing: 0) {
            head
            if isWhole { main.frame(maxWidth: .infinity).frame(height: most) } else { rolled }
            Group(subviews: foot) { parts in
                if !parts.isEmpty {
                    HStack(spacing: 10) { ForEach(parts) { $0 } }
                        .padding(.vertical, 14)
                        .padding(.horizontal, 20)
                        .overlay(alignment: .top) { Tone.line.frame(height: 1) }
                }
            }
        }
        .frame(maxHeight: isWhole ? max(268, room - 56) : nil)
        .type(14)
        .foregroundStyle(Tone.text)
        .disabled(isBusy)
        .preference(key: SheetBusy.self, value: isBusy)
    }

    /// 속의 높이는 여기까지. 온 높이를 쓰는 창에서는 남는 것이 머리 위와 아래 줄 밑으로 나뉜다.
    private var most: CGFloat { max(205, room - 200) }

    private var rolled: some View {
        ScrollView {
            main.frame(maxWidth: .infinity, alignment: .leading)
                .padding(.horizontal, 24)
                .padding(.vertical, 15)
                .onGeometryChange(for: CGFloat.self) { $0.size.height.rounded(.up) } action: { tall = $0 }
        }
        .scrollBounceBehavior(.basedOnSize)
        .frame(height: min(tall, most))
    }

    private var head: some View {
        HStack {
            Text(title).type(17, .semibold).foregroundStyle(Tone.strong).lineLimit(1).accessibilityAddTraits(.isHeader)
            Spacer(minLength: Space.small)
            if isBusy { Mark.running }
            DeskButton(.close, say("닫기"), size: 12, action: close)
        }
        .padding(.horizontal, 20)
        .deskHead(57)
    }
}

/// 창 안의 한 줄: 그림, 이름, 흐린 밑글.
public struct SheetRow: View {
    private let title: String
    private let icon: Icon
    private let sub: String?
    private let action: () -> Void

    public init(_ title: String, _ icon: Icon, sub: String? = nil, action: @escaping () -> Void) {
        self.title = title
        self.icon = icon
        self.sub = sub
        self.action = action
    }

    public var body: some View {
        Button(action: action) {
            HStack(spacing: 12) {
                Glyph(icon, 14).foregroundStyle(Tone.muted).frame(width: 20)
                VStack(alignment: .leading, spacing: 5) {
                    Text(title).type(14, .medium)
                    if let sub, !sub.isEmpty { Text(sub).type(12.5).foregroundStyle(Tone.faint) }
                }
                .lineLimit(1)
                Spacer(minLength: 0)
            }
            .padding(.horizontal, 10)
            .frame(minHeight: sub == nil ? 40 : 54)
        }
        .buttonStyle(DeskStyle(ink: Tone.text))
    }
}

public extension EnvironmentValues {
    /// 앱 창의 높이. 뜬 창이 얼마나 길어질 수 있는지 정한다.
    @Entry var sheetRoom: CGFloat = 800
}

/// 하던 것을 마칠 때까지 닫지 않는 창인가.
public struct SheetBusy: PreferenceKey {
    public static let defaultValue = false
    public static func reduce(value: inout Bool, nextValue: () -> Bool) { value = value || nextValue() }
}
#endif
