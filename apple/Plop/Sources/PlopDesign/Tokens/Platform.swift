import SwiftUI

#if os(macOS)
import AppKit
typealias PlatformColor = NSColor
typealias PlatformFont = NSFont
typealias PlatformView = NSView
public nonisolated let isMac = true
#else
import UIKit
typealias PlatformColor = UIColor
typealias PlatformFont = UIFont
typealias PlatformView = UIView
public nonisolated let isMac = false
#endif

/// Mac 값과 아이폰 값 가운데 하나.
public nonisolated func pick<T>(_ mac: T, _ phone: T) -> T { isMac ? mac : phone }

/// 밝음과 어두움, 대비 늘리기에 따라 스스로 바뀌는 색.
nonisolated func shade(_ choose: @escaping @Sendable (_ dark: Bool, _ high: Bool) -> PlatformColor) -> PlatformColor {
    #if os(macOS)
    NSColor(name: nil) { look in
        let found = look.bestMatch(from: [
            .aqua, .darkAqua, .accessibilityHighContrastAqua, .accessibilityHighContrastDarkAqua,
        ])
        return choose(
            found == .darkAqua || found == .accessibilityHighContrastDarkAqua,
            found == .accessibilityHighContrastAqua || found == .accessibilityHighContrastDarkAqua
        )
    }
    #else
    UIColor { trait in choose(trait.userInterfaceStyle == .dark, trait.accessibilityContrast == .high) }
    #endif
}
