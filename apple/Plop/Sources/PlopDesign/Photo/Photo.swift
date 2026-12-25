import SwiftUI

/// 그림 하나. 자리의 크기를 먼저 정해 두어 그림이 와도 화면이 밀리지 않는다.
/// `Photo(id, width: 120, height: 90)`
public struct Photo: View {
    private let id: String
    private let width: CGFloat?
    private let height: CGFloat
    private let fit: ContentMode
    private let radius: CGFloat
    private let words: String
    private let anchor: Alignment
    private let lost: () -> Void
    @State private var picture: CGImage?
    @State private var missing = false
    @State private var space: CGFloat = 0
    @Environment(\.photos) private var photos
    @Environment(\.displayScale) private var density

    /// width 를 주지 않으면 자리를 채운다. words 는 화면 읽기가 읽어 줄 설명. anchor 는 잘릴 때 남길 쪽(글이 든 화면은 위).
    /// 그림을 얻지 못하면 lost 를 부른다. 자리를 접고 싶은 화면이 쓴다.
    public init(
        _ id: String, width: CGFloat? = nil, height: CGFloat, fit: ContentMode = .fill,
        radius: CGFloat = Round.medium, words: String = "", anchor: Alignment = .center,
        lost: @escaping () -> Void = {}
    ) {
        self.id = id
        self.width = width
        self.height = height
        self.fit = fit
        self.radius = radius
        self.words = words
        self.anchor = anchor
        self.lost = lost
    }

    public var body: some View {
        ZStack {
            if let picture {
                Image(decorative: picture, scale: density).resizable().aspectRatio(contentMode: fit).transition(.opacity)
            } else if missing {
                Tone.fill.overlay { Glyph(.photo, 18, .light).foregroundStyle(Tone.trace) }
            } else {
                Skeleton(height: height, radius: 0)
            }
        }
        .frame(width: width, height: height, alignment: anchor)
        // 넓은 그림이 좁은 자리를 밀어내지 않게 줄어들 수 있어야 한다
        .frame(minWidth: width == nil ? 0 : nil, maxWidth: width == nil ? .infinity : nil, alignment: anchor)
        .onGeometryChange(for: CGFloat.self, of: \.size.width) { space = $0 }
        .clipShape(RoundedRectangle(cornerRadius: radius, style: .continuous))
        // 잘라도 넘친 그림은 눌리고 읽힌다. 보이는 자리만 눌리게
        .contentShape([.interaction, .accessibility], RoundedRectangle(cornerRadius: radius, style: .continuous))
        .task(id: Need(id: id, pixels: pixels)) { await fetch() }
        .accessibilityElement()
        .accessibilityLabel(words)
        .accessibilityAddTraits(.isImage)
        .accessibilityHidden(words.isEmpty)
    }

    private struct Need: Equatable {
        let id: String
        let pixels: Int
    }

    /// 자리를 덮을 만큼만. 창을 끌 때마다 다시 풀지 않게 큰 걸음으로 올린다.
    private var pixels: Int {
        let side = max(width ?? space, height) * density * (fit == .fill ? 1.5 : 1)
        return side <= 0 ? 0 : Int((side / 256).rounded(.up)) * 256
    }

    private func fetch() async {
        guard pixels > 0 else { return }
        // 폭이 조금 달라져 다시 푸는 동안 빈 자리가 보이지 않게
        if let ready = await photos.ready(id) { picture = ready }
        let found = await photos.image(id, pixels: pixels)
        guard !Task.isCancelled else { return }
        withAnimation(.easeOut(duration: 0.15)) {
            picture = found ?? picture
            missing = picture == nil
            if missing { lost() }
        }
    }
}
