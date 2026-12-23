import AppKit
import PlopDesign
import SwiftUI

/// 쓰던 앱을 뒤로 물리지 않고 그 위에 뜨는 판. 메뉴 막대의 판, 한 줄 창, 노치가 함께 쓴다.
///
/// 판은 가장 큰 크기로 두고 속은 비운다. 비어 있는 데를 누르면 뒤의 앱이 눌리므로, 자라고 주는 움직임은 SwiftUI 가 다 한다.
/// 늘 떠 있는 노치만은 접힌 동안 판도 접는다.
final class SlipPanel: NSPanel {
    /// 다른 데를 누르거나 esc 를 눌렀을 때.
    var left: () -> Void = {}
    /// 다른 데를 눌렀어도 그대로 둘 까닭이 있나(그새 파일을 끌어다 놓았다).
    var stays: () -> Bool = { false }
    private let takesKeys: Bool

    init<Face: View>(_ size: CGSize, takesKeys: Bool = true, level: NSWindow.Level, @ViewBuilder _ face: () -> Face) {
        self.takesKeys = takesKeys
        super.init(contentRect: CGRect(origin: .zero, size: size), styleMask: [.borderless, .nonactivatingPanel], backing: .buffered, defer: true)
        self.level = level
        isFloatingPanel = true
        hidesOnDeactivate = false
        isReleasedWhenClosed = false
        backgroundColor = .clear
        isOpaque = false
        hasShadow = false
        animationBehavior = .none
        collectionBehavior = [.canJoinAllSpaces, .fullScreenAuxiliary, .ignoresCycle, .stationary]
        let host = SlipHost(rootView: face().frame(maxWidth: .infinity, maxHeight: .infinity, alignment: .top))
        // 판의 크기는 판을 만든 쪽이 정한다
        host.sizingOptions = []
        contentView = host
    }

    override var canBecomeKey: Bool { takesKeys }
    override var canBecomeMain: Bool { false }

    override func resignKey() {
        super.resignKey()
        Task {
            // Finder 에서 파일을 집느라 떠난 것일 수 있다. 손을 뗄 때까지 두고 본다
            while NSEvent.pressedMouseButtons != 0 { try? await Task.sleep(for: .milliseconds(50)) }
            guard isVisible, !isKeyWindow else { return }
            if stays() { makeKey() } else { left() }
        }
    }

    override func cancelOperation(_ sender: Any?) { left() }
}

/// 앞에 나서지 않은 앱의 첫 누름은 버려진다. 노치의 단추가 한 번에 눌리게 받는다.
private final class SlipHost<Face: View>: NSHostingView<Face> {
    override func acceptsFirstMouse(for event: NSEvent?) -> Bool { true }
}

/// 판의 모양: 바탕, 가는 테, 그림자.
struct Slip<Content: View>: View {
    let width: CGFloat
    @ViewBuilder let content: Content
    /// 그림자가 잘리지 않게 판 둘레에 비우는 자리.
    static var margin: CGFloat { 20 }

    var body: some View {
        content
            .frame(width: width)
            // 그림자를 통째로 걸면 안의 카드와 단추에도 하나씩 더 생긴다. 바탕에만 건다
            .background { shape.fill(Tone.page).shadow(color: .black.opacity(0.22), radius: 14, y: 6) }
            .overlay { shape.strokeBorder(Tone.edge, lineWidth: 0.5) }
            .padding(.horizontal, Self.margin)
            .padding(.bottom, Self.margin)
    }

    private var shape: RoundedRectangle { RoundedRectangle(cornerRadius: Round.large, style: .continuous) }
}
