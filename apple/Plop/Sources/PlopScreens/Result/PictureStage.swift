import PlopData
import PlopDesign
import SwiftUI

/// 그림을 크게. 옆으로 넘기고, 두 손가락이나 두 번 눌러 키우고, 한 자리를 짚는다.
struct PictureStage: View {
    let shows: [Show]
    @Binding var turned: Show?
    let first: Show
    let isPointing: Bool
    /// 그림 둘레에 비워 두는 만큼. 이미 틀에 담겼으면 비우지 않는다.
    var margin = Space.large
    /// 그림만 남기고 위아래 단추를 감췄는지.
    @Binding var isBare: Bool
    let pointed: (UnitPoint) -> Void

    private var index: Int { shows.firstIndex { $0.id == (turned ?? first).id } ?? 0 }

    var body: some View {
        VStack(spacing: 0) {
            ScrollView(.horizontal) {
                LazyHStack(spacing: 0) {
                    ForEach(shows) { show in
                        Group {
                            if show.kind == .pair, let before = show.before, let after = show.after {
                                PairStage(before: before, after: after)
                            } else if let media = show.media ?? show.after ?? show.thumb {
                                ZoomPicture(media: media, name: show.title, isPointing: isPointing, margin: margin, isBare: $isBare, pointed: pointed)
                            }
                        }
                        .containerRelativeFrame([.horizontal, .vertical])
                        .id(show.id)
                    }
                }
                .scrollTargetLayout()
            }
            .scrollTargetBehavior(.paging)
            .scrollPosition(id: Binding { (turned ?? first).id } set: { id in turned = shows.first { $0.id == id } ?? turned })
            .scrollIndicators(.never)
            .scrollDisabled(shows.count < 2)
        }
        .overlay(alignment: .bottom) { if shows.count > 1, !isBare { steps.transition(.opacity) } }
        .focusable(shows.count > 1)
        .focusEffectDisabled()
        .onKeyPress(.leftArrow) { move(-1) }
        .onKeyPress(.rightArrow) { move(1) }
    }

    private var steps: some View {
        GlassGroup {
            GlassButton(.back, say("앞의 그림")) { _ = move(-1) }.disabled(index == 0)
            Text("\(index + 1) / \(shows.count)").type(.sub, .medium).foregroundStyle(Tone.muted).monospacedDigit().frame(minWidth: 44)
            GlassButton(.next, say("다음 그림")) { _ = move(1) }.disabled(index == shows.count - 1)
        }
        .padding(.vertical, Space.medium)
    }

    private func move(_ by: Int) -> KeyPress.Result {
        guard shows.indices.contains(index + by) else { return .ignored }
        withAnimation(Move.screen) { turned = shows[index + by] }
        return .handled
    }
}

/// 키우고 옮길 수 있는 그림 하나.
private struct ZoomPicture: View {
    let media: Media
    let name: String
    let isPointing: Bool
    let margin: CGFloat
    @Binding var isBare: Bool
    let pointed: (UnitPoint) -> Void
    @Environment(\.photos) private var photos
    @Environment(\.thud) private var thud
    @State private var picture: CGImage?
    @State private var missing = false
    @State private var scale: CGFloat = 1
    @State private var held: CGFloat = 1
    @State private var shift = CGSize.zero
    @State private var kept = CGSize.zero

    var body: some View {
        GeometryReader { space in
            ZStack {
                if let picture {
                    let size = fit(picture, in: space.size)
                    Image(decorative: picture, scale: 1).resizable().interpolation(.high)
                        .frame(width: size.width, height: size.height)
                        .onTapGesture(count: isPointing ? 1 : 2, coordinateSpace: .local) { at in
                            thud()
                            if isPointing { pointed(UnitPoint(x: at.x / size.width, y: at.y / size.height)) } else { toggle(at, size) }
                        }
                        .scaleEffect(scale)
                        .offset(shift)
                        .gesture(pan(size, space.size), isEnabled: scale > 1.01)
                        .accessibilityLabel(name)
                        .accessibilityAddTraits(.isImage)
                } else if missing {
                    StageFault(words: say("사진을 열지 못했어요."), icon: .photo) { await load() }
                } else {
                    Opening()
                }
            }
            .frame(width: space.size.width, height: space.size.height)
            .contentShape(Rectangle())
            .onTapGesture { if !isPointing { withAnimation(.easeOut(duration: 0.22)) { isBare.toggle() } } }
            .simultaneousGesture(pinch(space.size))
        }
        .clipped()
        .overlay(alignment: .bottom) { if isMac, picture != nil { tools } }
        .task(id: media) { await load() }
    }

    private func load() async {
        missing = false
        picture = await photos.image(media.path, pixels: 3072)
        missing = picture == nil
    }

    /// 마우스로 키우고 줄이는 단추.
    private var tools: some View {
        HStack(spacing: 4) {
            Button { zoom(1 / 1.4) } label: { Image(systemName: "minus").frame(width: 32, height: 34).contentShape(Rectangle()) }
                .disabled(scale <= 1).accessibilityLabel(say("축소"))
            Button(say("화면 맞춤")) { zoom(0) }.type(13, .medium)
            Button { zoom(1.4) } label: { Image(systemName: "plus").frame(width: 32, height: 34).contentShape(Rectangle()) }
                .disabled(scale >= 6).accessibilityLabel(say("확대"))
        }
        .buttonStyle(.plain)
        .foregroundStyle(Tone.strong)
        .padding(.horizontal, 8)
        .glass(Capsule())
        .padding(.bottom, 2)
    }

    private func zoom(_ by: CGFloat) {
        withAnimation(Move.small) {
            scale = min(max(scale * by, 1), 6)
            settle()
        }
    }

    private func fit(_ picture: CGImage, in space: CGSize) -> CGSize {
        let (w, h) = (CGFloat(picture.width), CGFloat(picture.height))
        let room = CGSize(width: max(1, space.width - margin * 2), height: max(1, space.height - margin * 2))
        let ratio = min(room.width / w, room.height / h)
        return CGSize(width: w * ratio, height: h * ratio)
    }

    private func pinch(_ space: CGSize) -> some Gesture {
        MagnifyGesture()
            .onChanged { scale = min(max(held * $0.magnification, 0.8), 8) }
            .onEnded { _ in withAnimation(Move.small) { settle() } }
    }

    private func pan(_ size: CGSize, _ space: CGSize) -> some Gesture {
        DragGesture()
            .onChanged { shift = CGSize(width: kept.width + $0.translation.width, height: kept.height + $0.translation.height) }
            .onEnded { _ in
                // 그림이 화면 밖으로 나가 버리지 않게 끝에서 멈춘다
                let room = CGSize(width: max(0, (size.width * scale - space.width) / 2), height: max(0, (size.height * scale - space.height) / 2))
                withAnimation(Move.small) {
                    shift = CGSize(width: min(max(shift.width, -room.width), room.width), height: min(max(shift.height, -room.height), room.height))
                }
                kept = shift
            }
    }

    private func settle() {
        if scale < 1.05 { (scale, shift, kept) = (1, .zero, .zero) }
        held = scale
    }

    /// 두 번 누르면 그 자리를 크게, 다시 두 번 누르면 원래대로.
    private func toggle(_ at: CGPoint, _ size: CGSize) {
        withAnimation(Move.small) {
            if scale > 1.05 { scale = 1 } else {
                scale = 2.5
                shift = CGSize(width: (size.width / 2 - at.x) * scale, height: (size.height / 2 - at.y) * scale)
                kept = shift
            }
            settle()
        }
    }
}

/// 바꾸기 전과 뒤. 손잡이를 밀어 견주거나 나란히 놓고 본다.
struct PairStage: View {
    let before: Media
    let after: Media
    @State private var isBeside = false
    @State private var cut: CGFloat = 0.5
    @State private var size: CGSize = .zero

    var body: some View {
        VStack(spacing: Space.medium) {
            if isBeside { beside } else { slide }
            Chooser($isBeside, [Choice(false, say("밀어 보기")), Choice(true, say("나란히"))])
        }
        .padding(Space.large)
    }

    private var beside: some View {
        ViewThatFits(in: .horizontal) {
            HStack(spacing: Space.small) { side(before, say("전")).frame(minWidth: 260); side(after, say("후")).frame(minWidth: 260) }
            VStack(spacing: Space.small) { side(before, say("전")); side(after, say("후")) }
        }
    }

    private func side(_ media: Media, _ word: String) -> some View {
        VStack(spacing: Space.tight) {
            Text(word).type(.sub, .medium).foregroundStyle(Tone.muted)
            GeometryReader { space in Photo(media.path, width: space.size.width, height: space.size.height, fit: .fit, radius: Round.small, words: word) }
        }
    }

    private var slide: some View {
        ZStack(alignment: .leading) {
            layer(after, say("후")).overlay(alignment: .topTrailing) { tag(say("후")) }
            layer(before, say("전"))
                .overlay(alignment: .topLeading) { tag(say("전")) }
                .mask(alignment: .leading) { Rectangle().frame(width: size.width * cut) }
            handle.offset(x: size.width * cut - 22)
        }
        .onGeometryChange(for: CGSize.self, of: \.size) { size = $0 }
        .clipShape(RoundedRectangle(cornerRadius: Round.medium, style: .continuous))
        .contentShape(Rectangle())
        .gesture(DragGesture(minimumDistance: 0).onChanged { cut = min(max($0.location.x / max(size.width, 1), 0), 1) })
        .accessibilityElement(children: .ignore)
        .accessibilityLabel(say("바꾸기 전과 뒤"))
        .accessibilityValue(Text(cut, format: .percent.precision(.fractionLength(0))))
        .accessibilityAdjustableAction { cut = min(max(cut + ($0 == .increment ? 0.1 : -0.1), 0), 1) }
    }

    private func layer(_ media: Media, _ word: String) -> some View {
        Photo(media.path, width: max(size.width, 1), height: max(size.height, 1), fit: .fit, radius: 0, words: word)
            .frame(maxWidth: .infinity, maxHeight: .infinity)
            .background(Tone.page)
    }

    private func tag(_ word: String) -> some View {
        Text(word).type(.tag, .semibold).foregroundStyle(.white).padding(.horizontal, 7).padding(.vertical, 3)
            .background(.black.opacity(0.55), in: Capsule()).padding(Space.small)
    }

    private var handle: some View {
        ZStack {
            Rectangle().fill(.white).frame(width: 2).shadow(color: .black.opacity(0.4), radius: 2)
            Circle().fill(.white).frame(width: 30, height: 30).shadow(color: .black.opacity(0.3), radius: 3)
                .overlay { Image(systemName: "arrow.left.and.right").font(.system(size: 12, weight: .semibold)).foregroundStyle(.black) }
        }
        .frame(width: 44)
        .allowsHitTesting(false)
    }
}
