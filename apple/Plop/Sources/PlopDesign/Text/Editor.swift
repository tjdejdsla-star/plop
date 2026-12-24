import SwiftUI
import UniformTypeIdentifiers

/// 여러 줄 입력칸. 한글 조합을 건드리지 않고, 정한 줄 수까지 자란 뒤에는 안에서 구른다.
/// Mac 은 돌아옴 글쇠로 보내고 shift 와 함께 누르면 줄을 바꾼다. 아이폰은 줄을 바꾸고 보내기는 단추로 한다.
/// `Editor($text, "메시지 입력", focus: $typing) { send() } paste: { items in attach(items) }`
public struct Editor: View {
    @Binding private var text: String
    private let hint: String
    private let lines: ClosedRange<Int>
    private let step: TypeStep
    private let size: CGFloat?
    private let gap: CGFloat
    private let fills: Bool
    /// 값이 없을 수도 있는 Binding 은 바뀌어도 화면이 다시 그려지지 않는다. 그래서 있는지는 따로 적는다.
    @Binding private var focus: Bool
    private let steered: Bool
    private let keys: ((EditorKey) -> Bool)?
    private let send: (() -> Void)?
    private let paste: (([Pasted]) -> Void)?
    @Environment(\.dynamicTypeSize) private var textSize
    @Environment(\.isEnabled) private var enabled

    /// lines 는 가장 낮을 때와 높을 때의 줄 수. 글씨 단계에 없는 크기는 size 와 gap(줄 사이)으로 준다. fills 면 글의 길이와 상관없이 받은 높이를 다 쓴다. keys 는 고르는 목록이 떠 있을 때 화살표와 esc 를 먼저 받아 처리하면 참을 돌려준다.
    public init(
        _ text: Binding<String>, _ hint: String, lines: ClosedRange<Int> = 1...8, step: TypeStep = .body, size: CGFloat? = nil, gap: CGFloat = 0, fills: Bool = false,
        focus: Binding<Bool>? = nil, send: (() -> Void)? = nil, paste: (([Pasted]) -> Void)? = nil,
        keys: ((EditorKey) -> Bool)? = nil
    ) {
        _text = text
        self.hint = hint
        self.lines = lines
        self.step = step
        self.size = size
        self.gap = gap
        self.fills = fills
        _focus = focus ?? .constant(false)
        steered = focus != nil
        self.keys = keys
        self.send = send
        self.paste = paste
    }

    /// 글씨 단계의 줄 사이와 자간을 따르나. 아이폰의 칸은 시스템 글씨 그대로 쓴다.
    private var spaced: Bool { isMac && size == nil }

    public var body: some View {
        let factor = step.factor(textSize)
        return EditorBox(text: $text, setup: EditorSetup(
            hint: hint, lines: lines, size: TypeStep.snap((size ?? step.size) * factor), gap: (spaced ? step.gap : gap) * factor,
            tracking: spaced ? step.tracking * factor : 0, fills: fills, enabled: enabled,
            focus: steered ? $focus : nil, wants: focus, keys: keys, send: send, paste: paste
        ))
        .overlay(alignment: .topLeading) {
            if text.isEmpty {
                // 아이폰의 굵은 커서와 첫 글자가 겹치지 않게 살짝 민다
                Group { if let size { Text(hint).type(size) } else { Text(hint).type(step).environment(\.isUntracked, !spaced) } }.foregroundStyle(Tone.hint).lineLimit(lines.lowerBound).padding(.leading, pick(0, 2))
                    .allowsHitTesting(false).accessibilityHidden(true)
            }
        }
    }
}

/// 입력칸이 먼저 물어보는 글쇠.
public nonisolated enum EditorKey: Sendable { case up, down, tab, escape, enter }

/// 붙여 넣은 그림이나 파일.
public nonisolated enum Pasted: Sendable {
    case image(Data, UTType)
    case file(URL)
}

struct EditorSetup {
    let hint: String
    let lines: ClosedRange<Int>
    let size: CGFloat
    let gap: CGFloat
    let tracking: CGFloat
    let fills: Bool
    let enabled: Bool
    let focus: Binding<Bool>?
    let wants: Bool
    let keys: ((EditorKey) -> Bool)?
    let send: (() -> Void)?
    let paste: (([Pasted]) -> Void)?

    var font: PlatformFont { .systemFont(ofSize: size) }

    /// 글자 모양. 새로 친 글에도 그대로 이어진다.
    var look: [NSAttributedString.Key: Any] {
        let style = NSMutableParagraphStyle()
        style.lineSpacing = gap
        // 보낸 뒤의 말풍선과 똑같이 낱말 사이에서 줄을 바꾼다
        style.lineBreakStrategy = .hangulWordPriority
        return [.font: font, .foregroundColor: Shade.strong, .kern: tracking, .paragraphStyle: style]
    }

    /// 줄 수만큼의 높이.
    func height(_ count: Int) -> CGFloat {
        let line = font.ascender - font.descender + font.leading
        return line * CGFloat(count) + gap * CGFloat(count - 1)
    }

    func clamp(_ height: CGFloat) -> CGFloat {
        min(max(height, self.height(lines.lowerBound)), self.height(lines.upperBound))
    }
}

extension NSTextLayoutManager {
    /// 글의 높이. limit 을 넘으면 그만 잰다. 아무리 긴 글도 보이는 만큼만 셈한다.
    func height(upTo limit: CGFloat) -> CGFloat {
        var height: CGFloat = 0
        enumerateTextLayoutFragments(from: documentRange.location, options: [.ensuresLayout, .ensuresExtraLineFragment]) { part in
            height = part.layoutFragmentFrame.maxY
            return height < limit
        }
        return height
    }
}

/// 글 상자와 바깥 값을 잇는다. 상자가 알린 글이 되돌아온 것이면 상자에 다시 쓰지 않아 조합이 끊기지 않는다.
struct EditorEcho {
    private var last = ""

    mutating func told(_ text: String) { last = text }

    /// 바깥에서 정말로 바꿨을 때만 참.
    mutating func isNew(_ text: String) -> Bool {
        guard text != last else { return false }
        last = text
        return true
    }
}
