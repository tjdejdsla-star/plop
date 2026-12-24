import CoreText
import SwiftUI

/// 글 상자에 넣을 색. 지금 화면의 밝기로 이미 정해져 있다.
struct Palette: Equatable {
    let ink, text, soft, faint, line, hair, mark, here, paper: NativeColor
    let added, addedWord, removed, removedWord: NativeColor

    init(_ look: Look, in environment: EnvironmentValues) {
        ink = look.ink.native(in: environment)
        text = look.text.native(in: environment)
        soft = look.soft.native(in: environment)
        faint = look.faint.native(in: environment)
        line = look.line.native(in: environment)
        hair = look.line.opacity(0.55).native(in: environment)
        mark = look.found(false).native(in: environment)
        here = look.found(true).native(in: environment)
        paper = look.paper.native(in: environment)
        added = look.added.native(in: environment)
        addedWord = look.addedWord.native(in: environment)
        removed = look.removed.native(in: environment)
        removedWord = look.removedWord.native(in: environment)
    }

    func found(_ isCurrent: Bool) -> NativeColor { isCurrent ? here : mark }

    func color(_ tone: Tone) -> NativeColor {
        switch tone {
        case .ink: ink
        case .text: text
        case .soft: soft
        case .faint: faint
        }
    }
}

nonisolated extension NSAttributedString.Key {
    /// 복사할 때 이 조각 대신 넣을 글(목록의 점과 번호)
    static let copyAs = NSAttributedString.Key("plop.copy")
    /// 이 줄의 글자 크기. 줄 높이 안에서 글자를 가운데 놓을 때 쓴다.
    static let base = NSAttributedString.Key("plop.base")
    /// 판에 놓을 글의 바탕. 흔히 쓰는 이름으로 두면 CoreText 가 줄 높이와 어긋나게 한 번 더 칠한다.
    static let wash = NSAttributedString.Key("plop.wash")
    /// 지금 보는 찾은 글
    static let here = NSAttributedString.Key("plop.here")
}

/// 이어지는 제목·문단·목록을 글 상자 하나에 담을 글로 만든다.
struct ProseText {
    let setting: Setting
    let palette: Palette
    let acts: Errands

    /// 목록이 한 겹 들어가는 폭, 표시와 글의 사이, 번호가 차지하는 가장 좁은 폭
    static let step: CGFloat = 18, space: CGFloat = 10, number: CGFloat = 18
    /// 목록의 점은 속이 빈 동그라미다: 지름, 선의 굵기, 글줄 바닥에서 띄운 높이.
    static func ring(_ depth: Int) -> (size: CGFloat, line: CGFloat, lift: CGFloat) { depth > 1 ? (4.5, 1.1, 2) : (5.5, 1.3, 2) }

    /// 덩이 하나의 글과, 표시를 뺀 본글이 시작하는 자리.
    func text(_ block: Block, after last: Block?) -> (text: NSAttributedString, lead: Int) {
        let quote = block.quote > 0
        switch block.body {
        case .heading(let h):
            let style = paragraph(block, after: last, line: setting.headingLine(h.level))
            let out = runs(h.text, face: setting.heading(h.level), tone: .ink, style: style)
            out.addAttributes(Native.heading(h.level), range: NSRange(location: 0, length: out.length))
            return (out, 0)
        case .item(let mark, let t):
            let style = paragraph(block, after: last, line: setting.line)
            let done = mark == .check(true)
            let out = NSMutableAttributedString(attributedString: sign(mark, depth: block.depth, style: style))
            let lead = out.length
            out.append(runs(t, face: setting.text, tone: quote ? .faint : done ? .soft : .text, style: style))
            return (out, lead)
        case .paragraph(let t):
            return (runs(t, face: setting.text, tone: quote ? .faint : .text, style: paragraph(block, after: last, line: setting.line)), 0)
        default: return (NSAttributedString(), 0)
        }
    }

    private func paragraph(_ block: Block, after last: Block?, line: CGFloat) -> NSParagraphStyle {
        let p = NSMutableParagraphStyle()
        p.minimumLineHeight = line
        p.maximumLineHeight = line
        p.lineBreakMode = .byWordWrapping
        p.lineBreakStrategy = .standard
        if let last { p.paragraphSpacingBefore = setting.points(Gap(from: last, to: block)) }
        let outer = CGFloat(block.depth) * setting.pt(Self.step)
        (p.firstLineHeadIndent, p.headIndent) = (outer, outer)
        if case .item(let mark, _) = block.body {
            p.firstLineHeadIndent = outer - setting.pt(Self.step)
            p.headIndent = p.firstLineHeadIndent + sign(mark, depth: block.depth) + setting.pt(Self.space)
            p.tabStops = [NSTextTab(textAlignment: .left, location: p.headIndent)]
        }
        return p
    }

    // MARK: 목록의 표시

    /// 표시가 차지하는 폭.
    private func sign(_ mark: Block.Mark, depth: Int) -> CGFloat {
        switch mark {
        case .dot: setting.pt(Self.ring(depth).size)
        case .number(let n): max(setting.pt(Self.number), Setting.width("\(n).", setting.count).rounded(.up))
        case .check: setting.pt(Self.number)
        }
    }

    private func sign(_ mark: Block.Mark, depth: Int, style: NSParagraphStyle) -> NSAttributedString {
        let pad = String(repeating: "  ", count: max(0, depth - 1))
        var look = attributes(setting.text, .soft, style)
        switch mark {
        case .dot:
            look[.copyAs] = pad + "• "
            let ring = Self.ring(depth), size = setting.pt(ring.size)
            return picture(Native.ring(size, line: setting.pt(ring.line), palette.faint), CGRect(x: 0, y: setting.pt(ring.lift), width: size, height: size), look)
        case .number(let n):
            look = attributes(setting.count, .faint, style)
            look[.copyAs] = pad + "\(n). "
            return NSAttributedString(string: "\(n).\t", attributes: look)
        case .check(let done):
            look[.copyAs] = pad + (done ? "☑ " : "☐ ")
            let image = Native.symbol(done ? "checkmark.square.fill" : "square", size: setting.body)?
                .tinted(done ? palette.soft : palette.faint, inner: done ? palette.paper : nil)
                .spoken(done ? Words.done : Words.undone)
            let size = image?.size ?? CGSize(width: setting.body, height: setting.body)
            return picture(image, CGRect(x: 0, y: (setting.body * 0.72 - size.height) / 2, width: size.width, height: size.height), look)
        }
    }

    private func picture(_ image: NativeImage?, _ bounds: CGRect, _ look: [NSAttributedString.Key: Any]) -> NSAttributedString {
        let box = NSTextAttachment()
        (box.image, box.bounds) = (image, bounds)
        let out = NSMutableAttributedString(attachment: box)
        out.append(NSAttributedString(string: "\t"))
        out.addAttributes(look, range: NSRange(location: 0, length: out.length))
        return out
    }

    // MARK: 글

    private func attributes(_ face: Face, _ tone: Tone, _ style: NSParagraphStyle) -> [NSAttributedString.Key: Any] {
        [.font: face.native, .foregroundColor: palette.color(tone), .paragraphStyle: style, .kern: face.tracking, .base: setting.body]
    }

    /// 판에 놓을 글. 줄 높이와 자리는 판이 정한다.
    func cell(_ inline: Inline, face: Face, tone: Tone, hits: [Finder.Hit] = [], current: Finder.Hit? = nil) -> NSAttributedString {
        let out = runs(inline, face: face, tone: tone, style: .default)
        out.enumerateAttribute(.backgroundColor, in: NSRange(location: 0, length: out.length)) { color, r, _ in
            guard let color else { return }
            out.removeAttribute(.backgroundColor, range: r)
            out.addAttribute(.wash, value: color, range: r)
        }
        for hit in hits where hit.range.upperBound <= out.length {
            out.addAttribute(.wash, value: palette.found(hit == current), range: NSRange(hit.range))
            if hit == current { out.addAttribute(.here, value: true, range: NSRange(hit.range)) }
        }
        return out
    }

    private func runs(_ inline: Inline, face: Face, tone: Tone, style: NSParagraphStyle) -> NSMutableAttributedString {
        let out = NSMutableAttributedString()
        for piece in inline.pieces {
            let url = piece.link.flatMap(acts.url)
            let d = Dress(piece.style, link: url != nil, face: face, tone: tone, hangul: piece.text.hasHangul)
            var look = attributes(d.face, d.tone, style)
            look[.base] = face.size
            if d.strike {
                look[.strikethroughStyle] = NSUnderlineStyle.single.rawValue
                look[.strikethroughColor] = palette.faint
            }
            if d.underline {
                look[.underlineStyle] = NSUnderlineStyle.single.rawValue
                look[.underlineColor] = palette.faint
            }
            if d.lift != 0 {
                look[.baselineOffset] = d.lift
                look[.init(kCTBaselineOffsetAttributeName as String)] = d.lift
            }
            if d.marked { look[.backgroundColor] = palette.mark }
            if let url { look[.link] = url }
            // 문단을 나누지 않고 줄만 바꾼다
            out.append(NSAttributedString(string: piece.text.replacing("\n", with: "\u{2028}"), attributes: look))
        }
        if out.length == 0 { out.append(NSAttributedString(string: "\u{200B}", attributes: attributes(face, tone, style))) }
        return out
    }
}

/// 글 상자의 속: 글과 줄 배치. Mac 과 아이폰이 함께 쓴다.
/// 옛 방식(TextKit 1)을 쓴다. 높이를 바로 알 수 있고 줄 높이를 한 점까지 정할 수 있어서다.
final class ProseBody: NSObject, NSLayoutManagerDelegate {
    let storage = NSTextStorage()
    let manager = NSLayoutManager()
    let container = NSTextContainer(size: CGSize(width: 320, height: CGFloat.greatestFiniteMagnitude))

    private var blocks: [Block] = []
    private var maker: ProseText?
    private var weave: (text: Weave, setting: Setting, palette: Palette)?
    /// 덩이마다 시작하는 자리(앞의 줄바꿈부터)와 본글이 시작하는 자리
    private var spots: [(start: Int, lead: Int)] = []
    private var heights: [CGFloat: CGFloat] = [:]
    private var hits: [NSRange] = []
    /// 지금 보는 찾은 글이 이 상자 안에 있다면 그 자리.
    private(set) var spot: NSRange?

    override init() {
        super.init()
        container.lineFragmentPadding = 0
        manager.delegate = self
        manager.usesFontLeading = false
        manager.addTextContainer(container)
        storage.addLayoutManager(manager)
    }

    /// 달라진 덩이부터 뒤만 바꾼다. 늘어나는 글에서 앞줄은 다시 앉히지 않는다. 바뀐 것이 없으면 false.
    @discardableResult
    func show(_ next: [Block], with text: ProseText) -> Bool {
        var same = 0
        if let maker, maker.setting == text.setting, maker.palette == text.palette {
            while same < min(blocks.count, next.count), blocks[same] == next[same] { same += 1 }
            if same == blocks.count, same == next.count { return false }
        }
        let from = same < spots.count ? spots[same].start : storage.length
        spots.removeLast(spots.count - same)
        let tail = NSMutableAttributedString()
        for i in same..<next.count {
            let (piece, lead) = text.text(next[i], after: i > 0 ? next[i - 1] : nil)
            let start = from + tail.length
            if i > 0 {
                let before = tail.length > 0 ? tail.attributes(at: tail.length - 1, effectiveRange: nil) : storage.attributes(at: max(0, from - 1), effectiveRange: nil)
                tail.append(NSAttributedString(string: "\n", attributes: before.filter { $0.key == .paragraphStyle || $0.key == .font || $0.key == .base }))
            }
            spots.append((start, from + tail.length + lead))
            tail.append(piece)
        }
        storage.beginEditing()
        storage.replaceCharacters(in: NSRange(location: from, length: storage.length - from), with: tail)
        storage.endEditing()
        (blocks, maker) = (next, text)
        heights = [:]
        hits = []
        return true
    }

    /// 코드와 출력. 바뀐 것이 없으면 false.
    @discardableResult
    func show(_ next: Weave, _ setting: Setting, _ palette: Palette) -> Bool {
        if let weave, weave.text == next, weave.setting == setting, weave.palette == palette { return false }
        weave = (next, setting, palette)
        storage.setAttributedString(next.native(setting, palette))
        heights = [:]
        spot = next.marks.first(where: \.isCurrent).map { NSRange($0.range) }
        return true
    }

    /// 글의 한 부분이 놓인 자리. 폭이 정해진 뒤에 물어야 맞다.
    func place(_ r: NSRange) -> CGRect {
        manager.boundingRect(forGlyphRange: manager.glyphRange(forCharacterRange: r, actualCharacterRange: nil), in: container)
    }

    func height(_ width: CGFloat) -> CGFloat {
        if let h = heights[width] { return h }
        lay(width)
        let h = manager.usedRect(for: container).height.rounded(.up)
        heights[width] = h
        return h
    }

    /// 이 폭으로 줄을 앉힌다.
    func lay(_ width: CGFloat) {
        let room = CGSize(width: width, height: .greatestFiniteMagnitude)
        if container.size != room { container.size = room }
        manager.ensureLayout(for: container)
    }

    // MARK: 줄

    /// 글씨마다 다른 위아래 여백에 흔들리지 않게, 모든 줄의 글자를 줄 높이 한가운데 놓는다.
    nonisolated func layoutManager(
        _ manager: NSLayoutManager, shouldSetLineFragmentRect rect: UnsafeMutablePointer<CGRect>, lineFragmentUsedRect used: UnsafeMutablePointer<CGRect>,
        baselineOffset: UnsafeMutablePointer<CGFloat>, in container: NSTextContainer, forGlyphRange glyphs: NSRange
    ) -> Bool {
        guard let storage = manager.textStorage, glyphs.length > 0 else { return false }
        let at = manager.characterIndexForGlyph(at: glyphs.location)
        guard at < storage.length, let style = storage.attribute(.paragraphStyle, at: at, effectiveRange: nil) as? NSParagraphStyle else { return false }
        let size = storage.attribute(.base, at: at, effectiveRange: nil) as? CGFloat ?? 15, line = style.minimumLineHeight
        // 앞 문단과의 사이는 첫 줄의 위쪽에 들어 있다
        let above = rect.pointee.height - line
        used.pointee.origin.y = rect.pointee.minY + max(0, above)
        used.pointee.size.height = line
        baselineOffset.pointee = max(0, above) + (line / 2 + size * 0.36).rounded()
        return true
    }

    /// 숫자와 세는 말("1.4권")은 줄이 바뀌어도 떨어지지 않게.
    nonisolated func layoutManager(_ manager: NSLayoutManager, shouldBreakLineByWordBeforeCharacterAt i: Int) -> Bool {
        guard i > 0, let text = manager.textStorage?.string as NSString?, i < text.length else { return true }
        let before = text.character(at: i - 1), after = text.character(at: i)
        return !((0xAC00...0xD7A3).contains(after) && ((0x30...0x39).contains(before) || before == 0x25))
    }

    // MARK: 찾은 글

    /// 찾은 글의 바탕을 칠한다.
    func mark(_ found: [Finder.Hit], current: Finder.Hit?) {
        spot = nil
        guard let palette = maker?.palette, !found.isEmpty || !hits.isEmpty else { return }
        storage.beginEditing()
        for r in hits where NSMaxRange(r) <= storage.length { storage.removeAttribute(.backgroundColor, range: r) }
        hits = []
        for hit in found {
            guard let i = blocks.firstIndex(where: { $0.id == hit.block }), i < spots.count else { continue }
            let r = NSRange(location: spots[i].lead + hit.range.lowerBound, length: hit.range.count)
            guard NSMaxRange(r) <= storage.length else { continue }
            storage.addAttribute(.backgroundColor, value: palette.found(hit == current), range: r)
            hits.append(r)
            if hit == current { spot = r }
        }
        storage.endEditing()
    }

    // MARK: 복사

    /// 고른 곳의 글. 목록의 점과 번호는 보통 글자로, 줄바꿈은 줄바꿈으로.
    func plain(_ range: NSRange) -> String {
        guard NSMaxRange(range) <= storage.length, range.length > 0 else { return "" }
        var out = ""
        storage.enumerateAttribute(.copyAs, in: range) { value, r, _ in
            if let sign = value as? String {
                // 표시의 일부만 골랐을 때도 한 번만 적는다
                out += sign
            } else {
                out += (storage.string as NSString).substring(with: r)
            }
        }
        return out.replacing("\u{2028}", with: "\n").replacing("\u{200B}", with: "").replacing("\u{FFFC}", with: "")
    }
}
