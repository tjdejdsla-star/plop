import SwiftUI

/// 파일 하나를 화면의 줄로 펼친 것. 줄마다 뷰 하나라 수만 줄이어도 보이는 것만 만든다.
nonisolated enum ChangeRow: Sendable, Identifiable {
    /// 뭉치 사이에 건너뛴 곳
    case gap(id: Int, skipped: Int, heading: String?)
    case line(id: Int, Patch.Line)
    case pair(id: Int, Patch.Line?, Patch.Line?)
    case note(id: Int, String)
    case pictures(id: Int, Patch.File)

    var id: Int {
        switch self {
        case .gap(let id, _, _), .line(let id, _), .pair(let id, _, _), .note(let id, _), .pictures(let id, _): id
        }
    }

    /// 파일마다 번호의 자리를 넉넉히 떼어 둔다.
    static let room = 1_000_000

    static func rows(_ file: Patch.File, beside: Bool) -> [ChangeRow] {
        var out: [ChangeRow] = [], next = file.id * room
        func add(_ make: (Int) -> ChangeRow) { out.append(make(next)); next += 1 }
        if let old = file.old { add { .note(id: $0, Words.renamed(old)) } }
        switch file.kind {
        case .picture: add { .pictures(id: $0, file) }
        case .binary: add { .note(id: $0, Words.binaryFile) }
        case .text where file.hunks.isEmpty:
            if file.added + file.removed > 0 { add { .note(id: $0, Words.lostLines) } } else if file.old == nil { add { .note(id: $0, Words.emptyChange) } }
        case .text: break
        }
        var end = 1
        for hunk in file.hunks {
            let skipped = max(0, hunk.old - end)
            if skipped > 0 || hunk.heading != nil { add { .gap(id: $0, skipped: skipped, heading: hunk.heading) } }
            if beside { for (a, b) in pairs(hunk.lines) { add { .pair(id: $0, a, b) } } } else { for l in hunk.lines { add { .line(id: $0, l) } } }
            end = hunk.old + hunk.lines.count { $0.kind != .added }
        }
        if file.isCut, !file.hunks.isEmpty { add { .note(id: $0, Words.cutFile) } }
        return out
    }

    /// 뺀 줄을 왼쪽에, 그 자리에 더한 줄을 오른쪽에.
    private static func pairs(_ lines: [Patch.Line]) -> [(Patch.Line?, Patch.Line?)] {
        var out: [(Patch.Line?, Patch.Line?)] = [], i = 0
        while i < lines.count {
            if lines[i].kind == .same { out.append((lines[i], lines[i])); i += 1; continue }
            var left: [Patch.Line] = [], right: [Patch.Line] = []
            while i < lines.count, lines[i].kind == .removed { left.append(lines[i]); i += 1 }
            while i < lines.count, lines[i].kind == .added { right.append(lines[i]); i += 1 }
            for k in 0..<max(left.count, right.count) { out.append((k < left.count ? left[k] : nil, k < right.count ? right[k] : nil)) }
        }
        return out
    }
}

/// 바뀐 줄 하나: 번호, 표시, 글.
struct ChangeLine: View {
    let line: Patch.Line?
    /// 줄 앞에 보일 번호. 좁은 화면과 나란히 놓을 때는 하나만.
    let numbers: Numbers
    let digits: Int
    var isPicked = false
    @Environment(\.setting) private var setting

    enum Numbers { case both, old, new }

    var body: some View {
        HStack(alignment: .top, spacing: 0) {
            if numbers == .both { number(line?.old) }
            number(numbers == .both ? line?.new : numbers == .old ? line?.old : line?.new ?? line?.old)
            Text(verbatim: sign).foregroundStyle(setting.look.soft).line(setting.codeLine, setting.mono).frame(width: setting.code * 1.4)
            Text(text)
                .line(setting.codeLine, setting.mono)
                .frame(maxWidth: .infinity, alignment: .leading)
                .padding(.trailing, setting.code * 0.8)
        }
        .font(setting.mono.font)
        .padding(.vertical, 0.5)
        .background(ground)
        .overlay(alignment: .leading) { if isPicked { setting.look.ink.frame(width: 2.5) } }
        .accessibilityElement(children: .ignore)
        .accessibilityLabel(line.map { "\(Words.line($0.kind, $0.new ?? $0.old ?? 0)), \($0.text)" } ?? "")
    }

    private func number(_ n: Int?) -> some View {
        Text(verbatim: n.map(String.init) ?? "")
            .font(.system(size: setting.small, design: .monospaced))
            .foregroundStyle(setting.look.faint)
            .lineLimit(1)
            .line(setting.codeLine, setting.mono)
            .frame(width: CGFloat(digits) * setting.small * 0.63 + setting.small * 0.9, alignment: .trailing)
    }

    private var sign: String {
        switch line?.kind {
        case .added: "+"
        case .removed: "−"
        default: ""
        }
    }

    private var ground: Color {
        guard let line else { return setting.look.removed }
        switch line.kind {
        case .same: return .clear
        case .added: return setting.look.added
        case .removed: return setting.look.removed
        }
    }

    /// 뺀 줄은 흐리고, 달라진 낱말에만 줄을 긋는다. 짝이 없으면 줄 전체에.
    private var text: AttributedString {
        guard let line else { return AttributedString() }
        let whole = line.text.utf8.count > CodeSheet.longestLine ? String(line.text.prefix(CodeSheet.longestLine / 2)) + "…" : line.text
        var out = AttributedString(whole.isEmpty ? " " : whole)
        let look = setting.look
        out.foregroundColor = line.kind == .removed ? look.faint : line.kind == .added ? look.ink : look.text
        if line.kind == .removed, line.words.isEmpty { out.strikethroughStyle = Text.LineStyle(pattern: .solid, color: look.faint) }
        let bytes = out.utf8
        for r in line.words {
            guard let a = bytes.index(bytes.startIndex, offsetBy: r.lowerBound, limitedBy: bytes.endIndex), let z = bytes.index(a, offsetBy: r.count, limitedBy: bytes.endIndex) else { break }
            if line.kind == .added {
                out[a..<z].backgroundColor = look.addedWord
                out[a..<z].font = setting.mono.with(.semibold).font
            } else {
                out[a..<z].backgroundColor = look.removedWord
                out[a..<z].foregroundColor = look.soft
                out[a..<z].strikethroughStyle = Text.LineStyle(pattern: .solid, color: look.soft)
            }
        }
        return out
    }
}

/// 전과 후의 그림.
struct ChangePictures: View {
    let file: Patch.File
    let load: @Sendable (Patch.File, Changes.Side) async -> CGImage?
    @Environment(\.setting) private var setting

    var body: some View {
        HStack(alignment: .top, spacing: setting.em(0.8)) {
            if file.change != .added { side(.before, Words.before) }
            if file.change != .removed { side(.after, Words.after) }
        }
        .padding(setting.em(0.8))
    }

    private func side(_ side: Changes.Side, _ name: String) -> some View {
        VStack(alignment: .leading, spacing: 6) {
            Text(name).font(setting.label.font).foregroundStyle(setting.look.soft)
            Loaded(name: "\(file.name), \(name)") { [load, file] in await load(file, side) }
        }
        .frame(maxWidth: .infinity, alignment: .leading)
    }

    private struct Loaded: View {
        let name: String
        let load: @Sendable () async -> CGImage?
        @Environment(\.setting) private var setting
        @State private var image: CGImage?
        @State private var lost = false

        var body: some View {
            Group {
                if let image {
                    Image(decorative: image, scale: 2).resizable().aspectRatio(contentMode: .fit).frame(maxWidth: CGFloat(image.width) / 2, maxHeight: 420)
                        .overlay { Rectangle().strokeBorder(setting.look.line, lineWidth: 0.5) }
                } else {
                    setting.look.fill.frame(height: 140).overlay { if lost { Text(Words.lostPicture).font(setting.face(setting.small + 1).font).foregroundStyle(setting.look.soft) } }
                }
            }
            .accessibilityElement(children: .ignore)
            .accessibilityLabel(name)
            .task {
                image = await load()
                lost = image == nil
            }
        }
    }
}
