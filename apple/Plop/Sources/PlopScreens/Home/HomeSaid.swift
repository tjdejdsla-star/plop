import PlopData
import PlopDesign
import PlopStore
import PlopWater
import SwiftUI

/// 물방울 아래의 한 자리. 한 번에 한 이야기만 놓인다: 내가 한 말, 물 말풍선 속의 답, 그 아래 한 줄.
struct HomeSaid: View {
    let plop: Plop
    /// 여기서 물었고 아직 한 글자도 오지 않은 답. 내가 한 말부터 놓는다.
    let coming: Int?
    /// 셋이 함께 쓸 수 있는 높이. 넘치면 답이 제 안에서 구른다.
    let most: CGFloat
    @Environment(WaterDirector.self) private var water

    var body: some View {
        let offer = plop.sorting.offer
        let shown = water.answer ?? coming
        ZStack(alignment: .top) {
            if let id = shown {
                HomeTold(talk: plop.home.talk(id), asked: plop.home.asked(before: id), offer: offer?.turn == .work(talk: id) ? offer : nil, plop: plop, most: most)
                    .id(id)
                    // 거둘 때는 물이 글을 데려가므로 여기서는 바로 비운다
                    .transition(.asymmetric(insertion: .opacity, removal: .identity))
            }
        }
        .frame(maxWidth: .infinity, alignment: .top)
        .animation(.easeOut(duration: 0.26), value: shown)
    }
}

private struct HomeTold: View {
    let talk: Talk?
    let asked: Talk?
    let offer: Offer?
    let plop: Plop
    let most: CGFloat
    @State private var askedHeight: CGFloat = 0
    @State private var scroll = HomeScroll()
    @State private var tug = HomeTug()
    @State private var isTouched = false
    @Environment(WaterDirector.self) private var water

    private static let gap: CGFloat = 12
    /// 물의 가장자리와 그림자가 아래 줄에 닿지 않을 만큼.
    private static let clear: CGFloat = 11

    var body: some View {
        VStack(alignment: .leading, spacing: Self.gap) {
            if let asked {
                HomeAsked(talk: asked).onGeometryChange(for: CGFloat.self, of: \.size.height) { askedHeight = $0 }
            }
            WaterAnswer(width: scroll.width) { _ in HomeAnswer(talk: talk, most: room, scroll: scroll) { EmptyView() } }
            .padding(.bottom, Self.clear)
            .padding(.trailing, 28)
            HomeTail(talk: talk, asked: asked, offer: offer, plop: plop, scroll: scroll, isPulled: tug.isPulled)
        }
        .tugged(tug, rolls: scroll.rolls, isDone: talk?.isDone == true, isTouched: $isTouched)
        .holdsSwipe()
        .onChange(of: isRead) { water.isRead = isRead }
        .onAppear { water.isRead = isRead }
        .onDisappear { water.isRead = false }
    }

    /// 만지는 동안, 메뉴가 떠 있는 동안, 이어서 쓰는 동안, 아래에 더 있는 동안, 소리나 영상을 트는 동안은 읽는 중이다.
    private var isRead: Bool {
        isTouched || scroll.isTouched || scroll.isHeld || scroll.reach.below || plop.pens[.home].isTyping || plop.media.speaker.now != nil
    }

    private var room: CGFloat {
        max(60, most - (asked == nil ? 0 : askedHeight + Self.gap) - Self.clear - Self.gap - HomeTail.height)
    }
}

/// 무엇에 대한 답인지 알 만큼만 보이는 내 말. 답보다 먼저 떠오르고, 물방울이 답을 삼킬 때 함께 스러진다.
private struct HomeAsked: View {
    let talk: Talk
    @State private var hasOpened = false
    @Environment(WaterDirector.self) private var water

    var body: some View {
        let isOpen = water.bubble.ink > 0
        Text(words)
            .tracking(-0.2)
            .type(.value)
            .foregroundStyle(Tone.muted)
            .lineLimit(3)
            .multilineTextAlignment(.leading)
            .minePlate()
            .seenThroughWater(words)
            .frame(maxWidth: .infinity, alignment: .trailing)
            .padding(.leading, 72)
            .opacity(isOpen || !hasOpened ? 1 : 0)
            .animation(.easeOut(duration: 0.15), value: isOpen)
            .onChange(of: isOpen) { if isOpen { hasOpened = true } }
            .accessibilityElement(children: .ignore)
            .accessibilityLabel(say("내가 한 말, \(words)"))
    }

    private var words: String { talk.text.isEmpty ? say("붙인 것 \(talk.media.count)개") : talk.text }
}

/// 말풍선 아래의 한 줄: 답한 AI 의 점과 이어진 것으로 가는 길, 답이 더 길면 이어 읽기. 글이 다 떠오른 뒤에 나타난다.
private struct HomeTail: View {
    let talk: Talk?
    let asked: Talk?
    let offer: Offer?
    let plop: Plop
    let scroll: HomeScroll
    let isPulled: Bool
    @State private var isOn = false
    @Environment(WaterDirector.self) private var water

    static let height: CGFloat = 16

    var body: some View {
        let isOpen = water.bubble.ink > 0, isReady = isOpen && !water.bubble.isLeaving && talk?.isDone == true
        let offer = water.bubble.isLeaving ? nil : offer
        HStack(spacing: 5) {
            if let talk {
                HStack(spacing: 5) {
                    if let worker = talk.worker { EngineDot(worker.ai.dot, side: 6) }
                    TalkRoads(talk: talk, place: talk.place ?? asked?.place, leads: false)
                }
                .opacity(isOn ? 1 : 0)
                .allowsHitTesting(isOn)
                .accessibilityHidden(!isOn)
            }
            Spacer(minLength: 0)
            if isOpen, scroll.rolls, scroll.reach.below { more.transition(.opacity.combined(with: .scale(scale: 0.92, anchor: .bottom))) }
        }
        .type(.sub)
        .foregroundStyle(Tone.faint)
        .frame(height: Self.height)
        .padding(.leading, 8)
        .padding(.trailing, 28)
        .animation(Move.small, value: scroll.reach.below)
        .overlay(alignment: .trailing) {
            ZStack {
                if let offer { OfferButton(offer: offer, plop: plop).transition(.opacity.combined(with: .scale(scale: 0.92, anchor: .trailing))) }
            }
            .padding(.trailing, 28)
            .animation(offer == nil ? .easeOut(duration: 0.15) : HomeOffer.spring, value: offer)
        }
        .opacity(isPulled ? 0 : 1)
        .animation(.easeOut(duration: isPulled ? 0.1 : 0.25), value: isPulled)
        .task(id: isReady) { await show(isReady) }
    }

    private func show(_ isReady: Bool) async {
        guard isReady else { return withAnimation(.easeOut(duration: 0.12)) { isOn = false } }
        try? await Task.sleep(for: .milliseconds(750))
        if !Task.isCancelled { withAnimation(.easeOut(duration: 0.3)) { isOn = true } }
    }

    private var more: some View {
        Button { withAnimation(Move.small) { scroll.turn() } } label: {
            HStack(spacing: 4) {
                Glyph(.bottom, 11, .semibold)
                Text(say("이어 읽기")).type(.tag, .semibold)
            }
            .foregroundStyle(Tone.inverse)
            .padding(.horizontal, 14)
            .frame(height: 30)
            .glass(Capsule(), tint: Tone.strong)
            .contentShape(.capsule)
        }
        .buttonStyle(.plain)
        // 나타나도 답이 밀리지 않게 줄의 높이만큼만 자리를 쓴다
        .padding(.vertical, (Self.height - 30) / 2)
        .accessibilityLabel(say("답이 아래에 더 있어요. 누르면 다음 부분으로 내려가요"))
    }
}
