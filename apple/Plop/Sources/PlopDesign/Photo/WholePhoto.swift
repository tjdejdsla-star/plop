import SwiftUI

/// 자르지 않고 통째로 보이는 그림. 너비에 맞추고, 세로로 긴 그림은 `most` 까지만 자라 왼쪽에 놓인다.
/// `WholePhoto(id, most: 300, words: "바뀐 화면")`
public struct WholePhoto: View {
    private let id: String
    private let most: CGFloat
    private let isFramed: Bool
    private let words: String
    private let lost: () -> Void
    @State private var picture: CGImage?
    @Environment(\.photos) private var photos
    @Environment(\.displayScale) private var density

    /// 그림을 얻지 못하면 lost 를 부른다. isFramed 면 세로로 긴 그림도 테두리는 온 너비를 두르고 그림은 그 가운데에 놓인다.
    public init(_ id: String, most: CGFloat, isFramed: Bool = isMac, words: String = "", lost: @escaping () -> Void = {}) {
        self.id = id
        self.most = most
        self.isFramed = isFramed
        self.words = words
        self.lost = lost
    }

    public var body: some View {
        let shape = RoundedRectangle(cornerRadius: 18, style: .continuous)
        ZStack {
            if let picture {
                Image(decorative: picture, scale: density).resizable().scaledToFit().transition(.opacity.animation(.easeOut(duration: 0.18)))
            } else {
                Tone.well.frame(maxWidth: .infinity, minHeight: 115, maxHeight: 160).overlay { Mark.running }
            }
        }
        // 너비를 함께 묶어야 세로로 긴 그림에 테두리가 딱 붙는다
        .frame(maxWidth: isFramed ? .infinity : picture.map { most * CGFloat($0.width) / CGFloat(max($0.height, 1)) }, maxHeight: most)
        .clipShape(shape)
        .overlay { shape.strokeBorder(pick(Tone.rule, Tone.line), lineWidth: 1).allowsHitTesting(false) }
        .frame(maxWidth: .infinity, alignment: .leading)
        .task(id: id) { await fetch() }
        .accessibilityElement()
        .accessibilityLabel(words)
        .accessibilityAddTraits(.isImage)
        .accessibilityHidden(words.isEmpty)
    }

    private func fetch() async {
        if let ready = await photos.ready(id) { picture = ready }
        let found = await photos.image(id, pixels: Int((most * 1.5 * density / 256).rounded(.up)) * 256)
        guard !Task.isCancelled else { return }
        picture = found ?? picture
        if picture == nil { lost() }
    }
}
