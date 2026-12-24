import PlopDesign
import SwiftUI

/// 단축키 한 묶음. Mac 의 메뉴와 도움말이 같은 표를 쓴다. 앱의 틀이 한 번 넣는다:
///
///     .environment(\.shortcuts, [Shortcuts(say("창"), [.init(say("뒤로"), "⌘[")])])
///
/// 넣지 않으면 도움말에 단축키 구획이 없다.
public nonisolated struct Shortcuts: Sendable, Equatable, Identifiable {
    public struct Line: Sendable, Equatable, Identifiable {
        public let words: String
        public let keys: String
        public var id: String { words }

        public init(_ words: String, _ keys: String) { (self.words, self.keys) = (words, keys) }
    }

    public let title: String
    public let lines: [Line]
    public var id: String { title }

    public init(_ title: String, _ lines: [Line]) { (self.title, self.lines) = (title, lines) }

    static var example: [Shortcuts] { [Shortcuts("창", [Line("뒤로", "⌘["), Line("앞으로", "⌘]")])] }
}

public extension EnvironmentValues {
    @Entry var shortcuts: [Shortcuts] = []
}

struct KeysPart: View {
    let groups: [Shortcuts]

    var body: some View {
        SettingGroup {
            ForEach(groups.flatMap(\.lines)) { line in
                HStack(spacing: 14) {
                    KeyCap(line.keys).frame(width: 120, alignment: .leading)
                    Text(line.words).type(.row, .regular).foregroundStyle(Tone.text).lineLimit(1)
                    Spacer(minLength: 0)
                }
                .padding(.horizontal, Space.row)
                .frame(minHeight: 41)
                .accessibilityElement(children: .combine)
            }
        }
    }
}
