import AppKit
import PlopDesign
import PlopScreens
import PlopStore
import SwiftUI

/// 메뉴 막대에 놓는 물방울과 그 옆의 짧은 글.
enum BarSign {
    /// 물방울이 18 칸을 꽉 채우는 크기.
    private static let side: CGFloat = 14.76

    /// 밝고 어두운 막대에 맞춰 macOS 가 색을 입힌다.
    static func drop() -> NSImage? {
        let paint = ImageRenderer(content: Glyph(.plop, Self.side).frame(width: 22, height: 18))
        paint.scale = 2
        let image = paint.nsImage
        image?.isTemplate = true
        return image
    }

    static func words(_ glance: Glance) -> NSAttributedString {
        NSAttributedString(
            string: glance.sign.map { " \($0)" } ?? "",
            attributes: [.font: NSFont.monospacedDigitSystemFont(ofSize: 13, weight: glance.turns > 0 ? .semibold : .regular)])
    }

    /// 화면 읽기가 말할 것.
    static func spoken(_ glance: Glance) -> String {
        if glance.turns > 0 { return say("plop, 내 차례 \(glance.turns)개") }
        if let going = glance.going.first { return say("plop, \(going.title) 하는 중") }
        return glance.isPaused ? say("plop, 잠깐 멈춤") : "plop"
    }
}
