import PlopDesign
import SwiftUI

/// 바뀐 파일과 줄. 색 없이 짙기로만 가른다: 더한 줄은 짙은 바탕, 뺀 줄은 흐리게 긋기.
///
///     Changes(patch)
///     Changes(patch) { choice in
///         // 고른 줄에 대해 말하기: choice.file.path, choice.from, choice.text
///     } picture: { file, side in
///         await load(file, side)
///     }
public struct Changes: View {
    /// 이보다 넓으면 앞뒤를 나란히 놓는다. Mac 의 오른쪽 칸은 900 까지 넓어진다.
    public static let roomy: CGFloat = 800

    public enum Side: Sendable { case before, after }
    public enum Style: Sendable, Hashable {
        /// 넓으면 나란히, 좁으면 한 줄로
        case fitting
        case single
        case beside
    }

    /// 말을 걸 줄들.
    public struct Choice {
        public let file: Patch.File
        public let lines: [Patch.Line]
        /// 화면에 보인 번호(새 번호, 뺀 줄은 옛 번호)
        public var from: Int { lines.first.map { $0.new ?? $0.old ?? 0 } ?? 0 }
        public var to: Int { lines.last.map { $0.new ?? $0.old ?? 0 } ?? 0 }
        public var text: String { lines.map { ($0.kind == .added ? "+" : $0.kind == .removed ? "-" : " ") + $0.text }.joined(separator: "\n") }
    }

    private let patch: Patch
    private let style: Style
    private let slots: Slots
    private let picture: @Sendable (Patch.File, Side) async -> CGImage?
    private let ask: ((Choice) -> Void)?

    public init(_ patch: Patch, style: Style = .fitting, ask: ((Choice) -> Void)? = nil, picture: @escaping @Sendable (Patch.File, Side) async -> CGImage? = { _, _ in nil }) {
        self.init(patch, style: style, slots: Slots(), ask: ask, picture: picture)
    }

    /// 코드 사이에 화면이 제 것(메모, 되돌리기)을 끼울 때.
    public init(_ patch: Patch, style: Style = .fitting, slots: Slots, ask: ((Choice) -> Void)? = nil, picture: @escaping @Sendable (Patch.File, Side) async -> CGImage? = { _, _ in nil }) {
        self.patch = patch
        self.style = style
        self.slots = slots
        self.picture = picture
        self.ask = ask
    }

    public var body: some View {
        GeometryReader { space in
            let beside = style == .beside || (style == .fitting && space.size.width >= Self.roomy)
            Sheets(patch: patch, beside: beside, width: space.size.width.rounded(.down), slots: slots, picture: picture, ask: ask)
        }
        .typeset()
    }
}

private struct Sheets: View {
    let patch: Patch
    let beside: Bool
    let width: CGFloat
    let slots: Changes.Slots
    let picture: @Sendable (Patch.File, Changes.Side) async -> CGImage?
    let ask: ((Changes.Choice) -> Void)?

    @Environment(\.setting) private var setting
    @Environment(\.palette) private var palette
    @State private var own: Set<Int>?
    @State private var rows: [Int: [ChangeRow]] = [:]
    @State private var pick: Pick?

    struct Pick: Equatable {
        var file: Int
        var from: Int
        var to: Int
        var range: ClosedRange<Int> { min(from, to)...max(from, to) }
    }

    /// 이보다 긴 파일과 기계가 만든 파일은 접힌 채로 시작한다.
    private static let long = 800

    var body: some View {
        ScrollView {
            slots.top
            LazyVStack(alignment: .leading, spacing: 0, pinnedViews: .sectionHeaders) {
                ForEach(patch.files) { file in
                    Section {
                        ForEach(isClosed(file) ? [] : rows[file.id] ?? []) { row in line(row, in: file) }
                    } header: {
                        FileHead(file: file, isOpen: !isClosed(file), tools: slots.file?(file)) { toggle(file) }
                    } footer: {
                        Color.clear.frame(height: isClosed(file) ? 0 : setting.em(1.2))
                    }
                }
            }
            .padding(.bottom, 48)
            slots.bottom
            if patch.files.isEmpty, slots.isPlain { Text(Words.noChange).font(setting.text.font).foregroundStyle(setting.look.soft).padding(setting.em(2)) }
        }
        .background(setting.look.paper)
        .task(id: Key(patch: patch, beside: beside)) { await prepare() }
    }

    private struct Key: Equatable {
        let patch: Patch
        let beside: Bool
    }

    private var closed: Set<Int>? {
        get { if let held = slots.closed { held.wrappedValue } else { own } }
        nonmutating set { if let held = slots.closed { held.wrappedValue = newValue } else { own = newValue } }
    }

    private func isClosed(_ file: Patch.File) -> Bool { closed?.contains(file.id) ?? startsClosed(file) }

    private func startsClosed(_ file: Patch.File) -> Bool { slots.startsClosed || file.isMade || file.lines > Self.long }

    private func toggle(_ file: Patch.File) {
        var now = closed ?? Set(patch.files.filter(startsClosed).map(\.id))
        if now.remove(file.id) == nil { now.insert(file.id) }
        closed = now
        if pick?.file == file.id { pick = nil }
    }

    private func prepare() async {
        pick = nil
        rows = await Self.spread(patch, beside: beside)
    }

    @concurrent nonisolated private static func spread(_ patch: Patch, beside: Bool) async -> [Int: [ChangeRow]] {
        Dictionary(patch.files.map { ($0.id, ChangeRow.rows($0, beside: beside)) }) { $1 }
    }

    // MARK: 줄

    @ViewBuilder private func line(_ row: ChangeRow, in file: Patch.File) -> some View {
        VStack(alignment: .leading, spacing: 0) {
            switch row {
            case .gap(_, let skipped, let heading, let hunk): GapRow(skipped: skipped, heading: heading, tools: slots.hunk?(file, file.hunks[hunk]))
            case .note(_, let text): Text(text).font(setting.face(setting.table).font).foregroundStyle(setting.look.soft).padding(.horizontal, setting.em(1)).padding(.vertical, setting.em(0.7))
            case .pictures(_, let file): ChangePictures(file: file, load: picture)
            case .line(let id, let l): change(nil, l, id, file, isBeside: false)
            case .pair(let id, let a, let b): change(a, b, id, file, isBeside: true)
            }
            if let below = slots.line { ForEach(row.lines.indices, id: \.self) { below(file, row.lines[$0]) } }
            if let pick, pick.file == file.id, pick.range.upperBound == row.id, let choice = choice(file) {
                if let compose = slots.compose { compose(choice) { self.pick = nil } } else { AskRow(choice: choice, cancel: { self.pick = nil }) { ask?(choice); self.pick = nil } }
            }
        }
    }

    private func change(_ old: Patch.Line?, _ new: Patch.Line?, _ id: Int, _ file: Patch.File, isBeside: Bool) -> some View {
        let sheet = ChangeSheet(setting: setting, palette: palette, digits: digits(file), width: width, isNarrow: width < 560)
        return ChangeLine(sheet: sheet, old: old, new: new, isBeside: isBeside, isPicked: picked(id, file))
            .onTapGesture { choose(id, file) }
            .accessibilityAddTraits(picked(id, file) ? .isSelected : [])
            .accessibilityAction { choose(id, file) }
    }

    private func digits(_ file: Patch.File) -> Int {
        max(2, String((file.hunks.last.map { max($0.old, $0.new) + $0.lines.count }) ?? 1).count)
    }

    private func picked(_ id: Int, _ file: Patch.File) -> Bool { pick?.file == file.id && pick?.range.contains(id) == true }

    /// 한 번 누르면 그 줄, 다른 줄을 이어서 누르면 거기까지, 고른 줄을 다시 누르면 그만둔다.
    private func choose(_ id: Int, _ file: Patch.File) {
        guard ask != nil || slots.compose != nil else { return }
        if let now = pick, now.file == file.id {
            pick = now.range.contains(id) ? nil : Pick(file: file.id, from: now.from, to: id)
        } else {
            pick = Pick(file: file.id, from: id, to: id)
        }
    }

    private func choice(_ file: Patch.File) -> Changes.Choice? {
        guard let pick else { return nil }
        let lines = (rows[file.id] ?? []).filter { pick.range.contains($0.id) }.flatMap(\.lines)
        return lines.isEmpty ? nil : .init(file: file, lines: lines)
    }
}

/// 파일 이름과 바뀐 줄의 수. 굴려도 위에 붙어 있다.
private struct FileHead: View {
    let file: Patch.File
    let isOpen: Bool
    let tools: AnyView?
    let toggle: () -> Void
    @Environment(\.setting) private var setting

    var body: some View {
        head.overlay(alignment: .topTrailing) { tools.padding(.top, setting.em(0.15)).padding(.trailing, setting.em(0.3)) }
    }

    private var head: some View {
        Button(action: toggle) {
            VStack(alignment: .leading, spacing: 0) {
                HStack(alignment: .firstTextBaseline, spacing: setting.em(0.5)) {
                    Image(systemName: "chevron.right")
                        .font(.system(size: setting.small - 1, weight: .semibold)).foregroundStyle(setting.look.faint)
                        .rotationEffect(.degrees(isOpen ? 90 : 0))
                    Text(file.name).font(setting.face(setting.table, .semibold).font).foregroundStyle(setting.look.ink).lineLimit(1).layoutPriority(1)
                    Text(file.folder).font(setting.face(setting.small).font).foregroundStyle(setting.look.faint).lineLimit(1).truncationMode(.head)
                    Spacer(minLength: 8)
                    if let badge { Text(badge).font(setting.face(setting.small).font).foregroundStyle(setting.look.soft).fixedSize() }
                    counts
                    if tools != nil { Color.clear.frame(width: 26, height: 1) }
                }
                .padding(.horizontal, setting.em(0.9)).padding(.vertical, setting.em(0.6))
                if let say = file.say { Text(say).font(setting.face(setting.small + 1).font).foregroundStyle(setting.look.soft).padding(.leading, setting.em(2.1)).padding(.trailing, setting.em(0.9)).padding(.bottom, setting.em(0.6)) }
                Hairline(color: setting.look.line)
            }
            .background(setting.look.paper)
            .contentShape(.rect)
        }
        .buttonStyle(.plain)
        .feel(isOpen)
        .accessibilityElement(children: .ignore)
        .accessibilityLabel([file.name, badge, file.added + file.removed > 0 ? Words.counts(file.added, file.removed) : nil].compactMap(\.self).joined(separator: ", "))
        .accessibilityAddTraits([.isHeader, .isButton])
        .accessibilityValue(isOpen ? Words.opened : Words.folded)
        .accessibilityHint(file.say ?? "")
    }

    private var badge: String? {
        switch file.change {
        case .added: Words.newFile
        case .removed: Words.goneFile
        default: nil
        }
    }

    private var counts: some View {
        HStack(spacing: 6) {
            if file.added > 0 { Text(verbatim: "+\(file.added)").foregroundStyle(setting.look.ink) }
            if file.removed > 0 { Text(verbatim: "−\(file.removed)").foregroundStyle(setting.look.faint) }
        }
        .font(.system(size: setting.small, weight: .medium).monospacedDigit())
        .fixedSize()
    }
}

/// 바뀌지 않아 건너뛴 곳.
private struct GapRow: View {
    let skipped: Int
    let heading: String?
    let tools: AnyView?
    @Environment(\.setting) private var setting

    var body: some View {
        HStack(spacing: setting.em(0.6)) {
            if skipped > 0 { Text(Words.same(skipped)).fixedSize() }
            if let heading { Text(verbatim: heading).font(.system(size: setting.small, design: .monospaced)).lineLimit(1) }
            if tools != nil { Spacer(minLength: 8) }
            tools
        }
        .font(setting.face(setting.small).font)
        .foregroundStyle(setting.look.faint)
        .padding(.horizontal, setting.em(0.9))
        .padding(.vertical, setting.em(0.4))
        .frame(maxWidth: .infinity, alignment: .leading)
        .background(setting.look.fill)
    }
}

/// 고른 줄 바로 아래에 나오는 단추.
private struct AskRow: View {
    let choice: Changes.Choice
    let cancel: () -> Void
    let ask: () -> Void

    var body: some View {
        HStack(spacing: 8) {
            Spacer()
            More(Words.cancel, action: cancel)
            More(Words.ask(min(choice.from, choice.to), max(choice.from, choice.to)), action: ask)
        }
        .padding(8)
    }
}
