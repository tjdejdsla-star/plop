import SwiftUI

/// 파일 하나를 화면의 줄로 펼친 것. 줄마다 뷰 하나라 수만 줄이어도 보이는 것만 만든다.
nonisolated enum ChangeRow: Sendable, Identifiable {
    /// 뭉치 사이에 건너뛴 곳
    case gap(id: Int, skipped: Int, heading: String?, hunk: Int)
    case line(id: Int, Patch.Line)
    case pair(id: Int, Patch.Line?, Patch.Line?)
    case note(id: Int, String)
    case pictures(id: Int, Patch.File)

    var id: Int {
        switch self {
        case .gap(let id, _, _, _), .line(let id, _), .pair(let id, _, _), .note(let id, _), .pictures(let id, _): id
        }
    }

    /// 이 줄에 든 코드의 줄. 나란히 볼 때는 둘일 수 있다.
    var lines: [Patch.Line] {
        switch self {
        case .line(_, let l): [l]
        case .pair(_, let a, let b): a == b ? [a].compactMap(\.self) : [a, b].compactMap(\.self)
        default: []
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
        for (i, hunk) in file.hunks.enumerated() {
            let skipped = max(0, hunk.old - end)
            if skipped > 0 || hunk.heading != nil || file.hunks.count > 1 { add { .gap(id: $0, skipped: skipped, heading: hunk.heading, hunk: i) } }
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
