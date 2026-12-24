import SwiftUI

public extension View {
    /// 대화의 스크롤. 맨 아래에서 시작하고, 맨 아래를 보고 있으면 글이 늘거나 글자판이 올라와도 거기 머문다.
    /// 위를 읽고 있으면 그대로 두고 내려가기 단추를 띄운다. 아래 막대보다 먼저 붙인다.
    /// `@State private var place = ScrollPosition()` 으로 시작한다. 처음부터 `edge: .bottom` 을 주면 글이 늘 때 따라가지 않는다.
    /// `ScrollView { … }.toBottom($place).bottomBar { … }`
    /// last 는 맨 아래에 있는 것의 이름. 위를 읽는 동안 이것이 바뀌면 단추가 "새 말"이 된다.
    /// news 를 주면 "새 말" 대신 화살표에 그 표시를 달고 오른쪽에 놓는다.
    /// spot 은 읽던 말의 이름. 위를 읽다가 다른 화면에 다녀와도 그 말부터 보인다. `ScrollPosition(idType: String.self)` 여야 한다.
    /// from 이 `.top` 이면 위에서 읽어 내려가는 글이다. 저절로 옮기지 않고 단추만 띄운다.
    func toBottom(_ place: Binding<ScrollPosition>, from start: UnitPoint = .bottom, away: CGFloat = 160, last: String? = nil, spot: Binding<String?>? = nil, news sign: Mark? = nil) -> some View {
        modifier(ToBottom(place: place, start: start, away: away, last: last, spot: spot, sign: sign))
    }
}

private struct ToBottom: ViewModifier {
    @Binding var place: ScrollPosition
    let start: UnitPoint
    let away: CGFloat
    let last: String?
    let spot: Binding<String?>?
    let sign: Mark?
    @State private var far = false
    @State private var news = false
    @State private var held = Held()
    @Environment(\.accessibilityReduceMotion) private var calm

    func body(content: Content) -> some View {
        content
            .scrollPosition($place)
            .defaultScrollAnchor(start, for: .initialOffset)
            .defaultScrollAnchor(start, for: .sizeChanges)
            .scrollDismissesKeyboard(.interactively)
            .onScrollGeometryChange(for: Reach.self) { space in
                // containerSize 는 막대와 글자판에 가려진 곳을 뺀 높이다
                let page = space.containerSize.height
                held.under = space.contentSize.height - space.visibleRect.maxY
                let left = held.under + (isMac ? held.foot : space.contentInsets.bottom)
                let hidden = max(space.contentSize.height - page, 0)
                held.past = isMac ? 0 : hidden < 1 ? space.visibleRect.minY + space.contentInsets.top : -left
                return Reach(far: left > away, isLow: left < 1, isPast: held.past > 1, hidden: hidden, page: page)
            } action: { old, now in
                look(now.far)
                if now.isPast { comeBack() }
                guard start == .bottom else { return }
                // 다 보이던 짧은 대화는 맨 위에 붙들려 있다. 글자판이 올라오거나 글이 들어와 넘치면 맨 아래로 옮긴다.
                // 아이폰에서는 새 높이가 스크롤 상자에 적히기 전이라 다음 차례에 옮겨야 듣는다
                if old.hidden < 1, now.hidden >= 1 {
                    Task { @MainActor in if !goBack() { goDown(now.hidden < now.page ? 0.3 : nil) } }
                } else if now.hidden > old.hidden, !now.isLow, !place.isPositionedByUser, place.viewID == nil {
                    // 내려가는 사이에 그림이 들어와 더 길어졌다
                    Task { @MainActor in goDown(nil) }
                }
            }
            .onScrollPhaseChange { _, phase in
                held.isByHand = phase == .tracking || phase == .interacting || phase == .decelerating
                comeBack()
            }
            // Mac 은 아래 막대가 낮아져도(카드가 사라질 때) 스크롤 상자에 적힌 막대의 높이가 앞의 것이라, 맨 아래인데도 단추가 남는다. 따로 잰다
            .onGeometryChange(for: CGFloat.self) { isMac ? $0.safeAreaInsets.bottom : 0 } action: { foot in
                guard isMac else { return }
                held.foot = foot
                look()
            }
            .onChange(of: last) { if far { news = true } }
            .onChange(of: place.viewID(type: String.self)) { _, id in if place.isPositionedByUser { spot?.wrappedValue = far ? id : nil } }
            .livelyScroll()
            .overlay(alignment: sign == nil ? .bottom : .bottomTrailing) {
                ZStack { if far { button } }
                    .padding(.bottom, 10)
                    .padding(.trailing, sign == nil ? 0 : 17)
                    .animation(Move.small, value: far)
            }
    }

    private var button: some View {
        Group {
            if news, sign == nil, !isMac {
                GlassButton(String(localized: "새 말", bundle: .module), .bottom, size: .small) { goDown(pick(0.25, 0.4)) }
            } else {
                #if os(iOS)
                Button { goDown(0.4) } label: { Glyph(.bottom, 15, .semibold).foregroundStyle(Tone.strong).frame(width: 40, height: 40).glass(Circle(), interactive: true) }
                    .buttonStyle(.plain)
                    .overlay(alignment: .topTrailing) {
                        if news, let sign { sign.background { Circle().fill(Tone.page).frame(width: 13, height: 13) }.offset(x: 4, y: -3).allowsHitTesting(false) }
                    }
                    .accessibilityLabel(String(localized: "맨 아래로", bundle: .module))
                #else
                GlassButton(.bottom, String(localized: "맨 아래로", bundle: .module)) { goDown(0.25) }
                #endif
            }
        }
        .transition(.scale(scale: 0.85).combined(with: .opacity))
    }

    /// Mac 에서는 두 소식(스크롤, 막대의 높이)이 어느 쪽이 먼저 올지 몰라 늘 마지막에 잰 둘로 본다.
    private func look(_ said: Bool = false) {
        far = isMac ? held.under + held.foot > away : said
        if !far { news = false }
    }

    /// 글자판이 올라오는 사이에 옮기면 드물게 글자판의 높이만큼 두 번 내려가, 글이 모두 화면 위로 나가고 빈 화면이 남는다. 글의 끝으로 데려온다.
    /// 손으로 끝을 당기는 동안에는 제자리로 튕겨 돌아오니 두고 본다.
    private func comeBack() {
        Task { @MainActor in
            if held.past > 1, !held.isByHand { place.scrollTo(edge: start == .bottom ? .bottom : .top) }
        }
    }

    /// 읽던 말이 있으면 거기로. 없으면 거짓.
    private func goBack() -> Bool {
        guard let id = spot?.wrappedValue else { return false }
        place.scrollTo(id: id, anchor: .top)
        return true
    }

    /// 시간을 안 주면 바로 옮긴다. 지난 대화가 한꺼번에 들어왔을 때는 굴러가는 것이 보이지 않아야 한다.
    private func goDown(_ seconds: Double?) {
        spot?.wrappedValue = nil
        withAnimation(calm ? nil : seconds.map { .smooth(duration: $0) }) { place.scrollTo(edge: .bottom) }
    }
}

/// 구르는 동안 매 장 바뀌는 것. 화면을 다시 그리게 하지 않는다.
private final class Held {
    /// 보이는 곳 아래로 남은 글의 높이. 아래 막대에 가려진 만큼은 0 보다 작다.
    var under: CGFloat = 0
    /// 아래 막대의 높이.
    var foot: CGFloat = 0
    /// 글의 끝을 지나쳐 빈 곳이 보이는 높이.
    var past: CGFloat = 0
    /// 손가락이 굴리는 중이거나 그 힘으로 구르는 중.
    var isByHand = false
}

/// 구르는 동안 매 장 바뀌는 값은 담지 않는다. far 는 단추를 띄울 만큼 멀어졌는지, isPast 는 끝을 지나쳤는지, hidden 은 화면에 다 들어오지 못하고 남는 높이.
private nonisolated struct Reach: Equatable {
    let far: Bool
    let isLow: Bool
    let isPast: Bool
    let hidden: CGFloat
    let page: CGFloat
}
