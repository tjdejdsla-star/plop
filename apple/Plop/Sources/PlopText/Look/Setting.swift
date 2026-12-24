import SwiftUI

/// 화면 하나의 조판 값: 글자 크기 설정을 셈에 넣은 글씨와 줄 높이.
nonisolated struct Setting: Equatable, Sendable {
    let look: Look
    let flat: Bool
    /// 본문 크기와 줄 높이
    let body: CGFloat
    let line: CGFloat
    /// 표와 코드. 너무 커지면 한 줄에 몇 글자 남지 않아 덜 키운다.
    let table: CGFloat
    let code: CGFloat
    /// 꼬리표와 시각
    let small: CGFloat

    init(_ look: Look, size: DynamicTypeSize = .large, flat: Bool = false) {
        let scale = Self.scale(size), tight = min(scale, 1.5)
        self.look = look
        self.flat = flat
        body = (look.body * scale * 2).rounded() / 2
        line = (body * look.leading).rounded()
        table = max(13, ((look.body - 1) * tight * 2).rounded() / 2)
        code = max(12.5, ((look.body - 2.5) * tight * 2).rounded() / 2)
        small = max(11, (12 * tight * 2).rounded() / 2)
    }

    private static func scale(_ size: DynamicTypeSize) -> CGFloat {
        switch size {
        case .xSmall: 0.86
        case .small: 0.92
        case .medium: 0.96
        case .large: 1
        case .xLarge: 1.1
        case .xxLarge: 1.2
        case .xxxLarge: 1.32
        case .accessibility1: 1.5
        case .accessibility2: 1.7
        case .accessibility3: 1.9
        case .accessibility4: 2.1
        case .accessibility5: 2.3
        @unknown default: 1
        }
    }

    /// 본문 글자 크기의 몇 배를 점으로.
    func em(_ n: Double) -> CGFloat { (body * n).rounded() }

    /// 보통 글자 크기에서의 점. 글자를 키우면 함께 커진다.
    func pt(_ n: CGFloat) -> CGFloat { n * body / look.body }

    /// 목록 한 줄의 높이. 이어지는 글보다 조금 좁다.
    var item: CGFloat { line - pt(1).rounded() }

    var isTight: Bool { flat || look.isTight }

    /// 한글이 섞인 한 줄의 제 높이. 영어 글씨의 위와 한글 글씨의 아래를 합친 만큼이다.
    private static let tall: CGFloat = 1.267

    /// 덩이 사이. 글줄은 줄 높이 안에 이미 위아래로 반 줄씩 비워 두었으므로 그만큼 뺀다.
    func points(_ gap: Gap) -> CGFloat {
        guard gap.times > 0 else { return 0 }
        let (step, head, solid): (CGFloat, CGFloat, CGFloat) = isTight ? (10, 10, 2) : (12, 14, 4)
        return max(0, pt(step * gap.times + head * gap.heads + solid * gap.solids) - (gap.lines * (line - body * Self.tall) - gap.items * (line - item)) / 2).rounded()
    }

    // MARK: 글씨

    func face(_ size: CGFloat, _ weight: Font.Weight = .regular) -> Face { Face(size: size, weight: weight, family: look.family) }

    var text: Face { face(body) }
    var label: Face { face(small, .medium) }
    var smallHead: Face { face(table - 1, .medium) }
    /// 목록의 번호
    var count: Face { Face(size: body - 0.5, weight: .medium, tabular: true, family: look.family) }
    var cell: Face { Face(size: table, tabular: true, family: look.family) }
    var mono: Face { Face(size: code, weight: .regular, mono: true, family: nil) }

    func heading(_ level: Int) -> Face {
        switch level {
        case 1: look.title.map { face(pt($0.size), $0.weight) } ?? face(body + pt(3), .bold)
        case 2: face(body + pt(1.5), .bold)
        default: face(body + pt(0.5), .semibold)
        }
    }

    func headingLine(_ level: Int) -> CGFloat { (heading(level).size * Self.tall).rounded() }

    var codeLine: CGFloat { (code * 1.5).rounded() }
    /// 표의 줄은 시스템 글씨의 제 줄 사이를 쓴다.
    var tableLine: CGFloat { (table * 1.2).rounded() }

    func color(_ tone: Tone) -> Color {
        switch tone {
        case .ink: look.ink
        case .text: look.text
        case .soft: look.soft
        case .faint: look.faint
        }
    }
}

extension View {
    /// 줄 높이를 정한다. 시스템은 남는 높이를 모두 글자 아래에 두므로, 글자가 줄 한가운데 오게 내린다.
    /// 바깥 글씨의 줄 사이는 여기에 또 더해지므로 비운다.
    func line(_ height: CGFloat, _ face: Face) -> some View {
        lineHeight(.exact(points: height)).lineSpacing(0).offset(y: face.drop(in: height))
    }
}

nonisolated enum Tone: Sendable, Hashable { case ink, text, soft, faint }

/// 글씨 하나.
nonisolated struct Face: Hashable, Sendable {
    var size: CGFloat
    var weight: Font.Weight = .regular
    var italic = false
    var mono = false
    /// 숫자의 폭을 모두 같게(표)
    var tabular = false
    var family: String?

    /// 글자 사이. 한글은 조금 좁혀야 낱말이 뭉쳐 보인다.
    var tracking: CGFloat { mono ? 0 : size >= 16.5 && weight != .regular ? -size * 0.022 : -size * 0.009 }

    func drop(in line: CGFloat) -> CGFloat { line / 2 + size * 0.36 - (native.ascender * 2).rounded(.up) / 2 }

    func with(_ weight: Font.Weight) -> Face {
        var f = self
        f.weight = weight
        return f
    }
}

/// 글 조각 하나가 입는 옷.
nonisolated struct Dress: Hashable, Sendable {
    var face: Face
    var tone: Tone
    var strike = false
    var underline = false
    var marked = false
    /// 위첨자와 아래첨자
    var lift: CGFloat = 0

    init(_ style: Piece.Style, link: Bool, face base: Face, tone: Tone, hangul: @autoclosure () -> Bool) {
        face = base
        self.tone = tone
        if style.contains(.bold) {
            face.weight = .bold
        }
        if style.contains(.italic) { face.italic = true }
        if style.contains(.code) {
            // 한글은 고정 폭 글씨가 없어 어긋나 보인다. 본문 글씨로 또렷하게만 한다
            if hangul() { face.weight = base.weight == .regular ? .semibold : base.weight } else {
                face.mono = true
                face.size = max(12, (base.size * 0.89 * 2).rounded() / 2)
                if tone == .text { self.tone = .soft }
            }
        }
        if style.contains(.strike) {
            strike = true
            self.tone = .faint
        }
        if style.contains(.raised) || style.contains(.lowered) {
            lift = base.size * (style.contains(.raised) ? 0.34 : -0.14)
            face.size = (base.size * 0.7).rounded()
        }
        marked = style.contains(.marked)
        underline = link
    }
}

extension Setting {
    /// SwiftUI 의 `Text` 에 넣을 글.
    func attributed(_ inline: Inline, face: Face, tone: Tone = .text, acts: Errands, hits: [Finder.Hit] = [], current: Finder.Hit? = nil) -> AttributedString {
        var out = AttributedString()
        for piece in inline.pieces {
            let url = piece.link.flatMap(acts.url)
            let d = Dress(piece.style, link: url != nil, face: face, tone: tone, hangul: piece.text.hasHangul)
            var part = AttributedString(piece.text)
            part.font = d.face.font
            part.foregroundColor = color(d.tone)
            part.tracking = d.face.tracking
            if d.strike { part.strikethroughStyle = Text.LineStyle(pattern: .solid, color: look.faint) }
            if d.underline { part.underlineStyle = Text.LineStyle(pattern: .solid, color: look.faint) }
            if d.lift != 0 { part.baselineOffset = d.lift }
            if d.marked { part.backgroundColor = look.mark }
            if let url { part.link = url }
            out += part
        }
        return marked(out, hits, current)
    }

    /// 찾은 글의 바탕을 칠한다.
    func marked(_ text: AttributedString, _ hits: [Finder.Hit], _ current: Finder.Hit?) -> AttributedString {
        hits.reduce(into: text) { out, hit in
            if let r = Range(NSRange(hit.range), in: out) { out[r].backgroundColor = look.found(hit == current) }
        }
    }
}
