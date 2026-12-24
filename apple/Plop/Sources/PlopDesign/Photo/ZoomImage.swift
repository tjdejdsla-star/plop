import SwiftUI

/// 자리에 맞춰 놓은 그림. 두 손가락으로 벌리거나 두 번 누르면 커지고, 커진 동안 끌어 옮긴다.
public struct ZoomImage: View {
    private let picture: CGImage
    private let name: String
    @State private var scale: CGFloat = 1
    @State private var held: CGFloat = 1
    @State private var shift = CGSize.zero
    @State private var kept = CGSize.zero

    public init(picture: CGImage, name: String) {
        self.picture = picture
        self.name = name
    }

    public var body: some View {
        GeometryReader { space in
            let size = fit(in: space.size)
            Image(decorative: picture, scale: 1).resizable().interpolation(.high)
                .frame(width: size.width, height: size.height)
                .onTapGesture(count: 2, coordinateSpace: .local) { toggle($0, size) }
                .scaleEffect(scale)
                .offset(shift)
                .gesture(pan(size, space.size), isEnabled: scale > 1.01)
                .frame(width: space.size.width, height: space.size.height)
                .contentShape(Rectangle())
                .simultaneousGesture(pinch)
                .accessibilityElement()
                .accessibilityLabel(name)
                .accessibilityAddTraits(.isImage)
        }
        .clipped()
    }

    private func fit(in space: CGSize) -> CGSize {
        let ratio = min(space.width / CGFloat(max(picture.width, 1)), space.height / CGFloat(max(picture.height, 1)))
        return CGSize(width: CGFloat(picture.width) * ratio, height: CGFloat(picture.height) * ratio)
    }

    private var pinch: some Gesture {
        MagnifyGesture()
            .onChanged { scale = min(max(held * $0.magnification, 0.8), 6) }
            .onEnded { _ in withAnimation(Move.small) { settle() } }
    }

    private func pan(_ size: CGSize, _ space: CGSize) -> some Gesture {
        DragGesture()
            .onChanged { shift = CGSize(width: kept.width + $0.translation.width, height: kept.height + $0.translation.height) }
            .onEnded { _ in
                // 그림이 자리 밖으로 나가 버리지 않게 끝에서 멈춘다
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
            if scale > 1.05 {
                scale = 1
            } else {
                scale = 2
                shift = CGSize(width: (size.width / 2 - at.x) * scale, height: (size.height / 2 - at.y) * scale)
                kept = shift
            }
            settle()
        }
    }
}
