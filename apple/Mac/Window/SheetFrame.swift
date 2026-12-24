import PlopDesign
import PlopScreens
import SwiftUI

/// 하던 일 위에 뜨는 창의 틀: 이름과 닫기, 넘치면 구르는 속, 있으면 아래 단추 줄.
///
///     SheetFrame(say("보낼 곳"), close: close) { … } foot: { Spacer(); DeskPill(say("취소"), action: close) }
struct SheetFrame<Content: View, Foot: View>: View {
    private let title: String
    private let isBusy: Bool
    private let isWhole: Bool
    private let close: () -> Void
    private let content: Content
    private let foot: Foot
    @State private var height: CGFloat = 280
    @Environment(\.sheetRoom) private var room

    /// isWhole 이면 속이 스스로 구르고 창의 높이를 다 쓴다(살펴보기, 파일 고치기).
    init(
        _ title: String, isBusy: Bool = false, isWhole: Bool = false, close: @escaping () -> Void,
        @ViewBuilder content: () -> Content, @ViewBuilder foot: () -> Foot = { EmptyView() }
    ) {
        (self.title, self.isBusy, self.isWhole, self.close) = (title, isBusy, isWhole, close)
        (self.content, self.foot) = (content(), foot())
    }

    var body: some View {
        VStack(spacing: 0) {
            HStack {
                Text(title).type(17, .semibold).foregroundStyle(Tone.strong).lineLimit(1).accessibilityAddTraits(.isHeader)
                Spacer(minLength: Space.small)
                if isBusy { PlopDesign.Mark.running }
                DeskButton(.close, say("닫기"), size: 12, action: close).disabled(isBusy)
            }
            .padding(.horizontal, 20)
            .deskHead(57)
            if isWhole {
                content.frame(maxWidth: .infinity, maxHeight: .infinity)
            } else {
                ScrollView {
                    content.frame(maxWidth: .infinity, alignment: .leading)
                        .padding(.horizontal, 24)
                        .padding(.vertical, 15)
                        .onGeometryChange(for: CGFloat.self) { $0.size.height.rounded(.up) } action: { height = $0 }
                }
                .scrollBounceBehavior(.basedOnSize)
                .frame(height: min(height, max(205, room.height - 200)))
            }
            if Foot.self != EmptyView.self {
                HStack(spacing: 10) { foot }
                    .padding(.vertical, 14)
                    .padding(.horizontal, 20)
                    .overlay(alignment: .top) { Rectangle().fill(Tone.line).frame(height: 1) }
            }
        }
        .frame(maxHeight: isWhole ? max(268, room.height - 56) : nil)
        .type(14)
        .foregroundStyle(Tone.text)
        .disabled(isBusy)
    }
}

extension EnvironmentValues {
    /// 뜨는 창이 쓸 수 있는 자리: 뒤에 있는 큰 창의 크기.
    @Entry var sheetRoom = CGSize(width: 1180, height: 800)
}

/// 창 안의 한 줄: 그림, 이름, 그 아래 흐린 한 줄.
struct SheetRow: View {
    private let title: String
    private let icon: Icon
    private let sub: String?
    private let press: () -> Void

    init(_ title: String, _ icon: Icon, sub: String? = nil, press: @escaping () -> Void) {
        (self.title, self.icon, self.sub, self.press) = (title, icon, sub, press)
    }

    var body: some View {
        Button(action: press) {
            HStack(spacing: 12) {
                Glyph(icon, 14).foregroundStyle(Tone.muted).frame(width: 20)
                VStack(alignment: .leading, spacing: 5) {
                    Text(title).type(14, .medium).lineLimit(1)
                    if let sub, !sub.isEmpty { Text(sub).type(12.5).foregroundStyle(Tone.faint).lineLimit(1) }
                }
                Spacer(minLength: 0)
            }
            .padding(.horizontal, 10)
            .frame(minHeight: sub == nil ? 40 : 54)
        }
        .buttonStyle(DeskStyle(ink: Tone.text))
    }
}
