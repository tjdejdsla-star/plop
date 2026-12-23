import AppKit
import PlopDesign
import PlopScreens
import SwiftUI

/// ⌘K 로 뜨는 찾기 판.
struct Finder: View {
    let studio: Studio

    var body: some View {
        GeometryReader { space in
            ZStack(alignment: .top) {
                Color.black.opacity(0.16)
                    .contentShape(Rectangle())
                    .onTapGesture(perform: close)
                    .accessibilityLabel(say("닫기"))
                    .accessibilityAddTraits(.isButton)
                SearchPanel(close: close)
                    .frame(width: min(640, space.size.width - 48), height: min(560, space.size.height - 120))
                    .background(Tone.page)
                    .clipShape(RoundedRectangle(cornerRadius: 20, style: .continuous))
                    .overlay { RoundedRectangle(cornerRadius: 20, style: .continuous).strokeBorder(Tone.line, lineWidth: 0.5).allowsHitTesting(false) }
                    .shadow(color: .black.opacity(0.18), radius: 30, y: 12)
                    .padding(.top, 64)
                    .accessibilityAddTraits(.isModal)
            }
        }
        .background { Button("", action: close).keyboardShortcut(.cancelAction).opacity(0).accessibilityHidden(true) }
        // 옅게 나타나는 동안에는 커서를 받지 못한다
        .transition(.asymmetric(insertion: .identity, removal: .opacity))
        // 다른 칸에 커서가 있으면 놓아야 찾는 칸이 커서를 받는다
        .onAppear { NSApp.keyWindow?.makeFirstResponder(nil) }
    }

    private func close() { studio.isFinding = false }
}
