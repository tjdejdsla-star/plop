import PlopData
import PlopDesign
import PlopStore
import SwiftUI

/// 쓰는 글 위에 놓이는 것: 답하려는 말, 붙인 것, 내가 정해 둔 것. 아무것도 없으면 자리도 없다.
struct Tray: View {
    let pen: Pen
    /// 하던 일에 바로 끼워 넣기로 했나.
    var showsNow = false
    /// 붙인 것의 줄을 옆으로 들이는 만큼. 없으면 놓지 않는다. Mac 의 쓰는 칸은 글과 한 판에 담는다.
    var filesInset: CGFloat? = 0
    /// 답하려는 말을 옆으로 들이는 만큼.
    var citedInset: CGFloat = 6

    var body: some View {
        if pen.cited != nil || hasFiles || !chips.isEmpty {
            VStack(alignment: .leading, spacing: Space.small) {
                if hasFiles { FilesStrip(pen: pen).padding(.horizontal, filesInset) }
                if !chips.isEmpty { Flow(spacing: 6) { ForEach(chips) { ChipView(chip: $0) } }.padding(.horizontal, 6) }
                if let cited = pen.cited { quote(cited).padding(.horizontal, citedInset) }
            }
        }
    }

    private var hasFiles: Bool { filesInset != nil && pen.hasFiles }

    private func quote(_ words: String) -> some View {
        HStack(spacing: Space.small) {
            Glyph(.answer, 11.5, .semibold).foregroundStyle(Tone.faint)
            Text(say("답장")).type(.tag, .semibold).foregroundStyle(Tone.muted)
            Text(words).type(.sub).foregroundStyle(Tone.faint).lineLimit(1).frame(maxWidth: .infinity, alignment: .leading)
            DropButton(words: say("답장 그만두기")) { pen.cited = nil }
        }
        .padding(.leading, 12)
        .padding(.trailing, 6)
        .frame(minHeight: 34)
        .background(Tone.fill, in: RoundedRectangle(cornerRadius: 12, style: .continuous))
        .transition(.opacity.combined(with: .move(edge: .bottom)))
    }

    // MARK: 정해 둔 것

    struct Chip: Identifiable {
        let id: String
        let words: String
        let icon: Icon
        let drop: () -> Void
    }

    private var chips: [Chip] {
        var out: [Chip] = []
        if showsNow { out.append(Chip(id: "now", words: say("하던 일에 바로 반영"), icon: .move) { pen.isNow = false }) }
        if pen.branch != nil { out.append(Chip(id: "branch", words: say("새 스레드로 갈라서"), icon: .move) { pen.branch = nil }) }
        switch pen.mode {
        case .auto: break
        case .ask: out.append(Chip(id: "mode", words: say("묻기만"), icon: .talk) { pen.mode = .auto })
        case .task: out.append(Chip(id: "mode", words: say("일로 맡기기"), icon: .work) { pen.mode = .auto })
        }
        // Mac 은 보낼 곳이 작성칸 안에 늘 적혀 있다
        if !isMac, let project = pen.project { out.append(Chip(id: "project", words: project, icon: .project) { pen.project = nil }) }
        if let folder = pen.folder { out.append(Chip(id: "folder", words: folder.name, icon: .folder) { pen.folder = nil }) }
        if let mac = pen.macName { out.append(Chip(id: "mac", words: mac, icon: .mac) { pen.mac = nil }) }
        if let start = pen.start { out.append(Chip(id: "start", words: start.name, icon: .move) { pen.start = nil }) }
        return out
    }

    private struct ChipView: View {
        let chip: Chip

        var body: some View {
            Button(action: chip.drop) {
                HStack(spacing: 5) {
                    Glyph(chip.icon, 11)
                    Text(chip.words).type(.sub, .medium).lineLimit(1)
                    Glyph(.close, 8, .bold).foregroundStyle(Tone.faint)
                }
                .foregroundStyle(Tone.text)
                .padding(.horizontal, 10)
                .frame(minHeight: 28)
                .background(Tone.chosen, in: Capsule())
                .contentShape(Capsule())
            }
            .buttonStyle(.plain)
            .accessibilityLabel(chip.words)
            .accessibilityHint(say("누르면 빼요"))
        }
    }
}

extension Target {
    /// 아이폰의 아래 탭 위에 늘 있는 칸인가. 그 위의 줄은 화면 끝까지 간다.
    var isDocked: Bool {
        switch self {
        case .home, .new, .room: !isMac
        default: false
        }
    }
}

/// 작은 빼기 단추.
struct DropButton: View {
    private static let side: CGFloat = 34
    let words: String
    let action: () -> Void

    var body: some View {
        Button(action: action) {
            Glyph(.close, 9, .bold).foregroundStyle(Tone.faint).frame(width: Self.side, height: Self.side).contentShape(Rectangle())
        }
        .buttonStyle(.plain)
        // 누르는 자리는 넉넉하되 줄의 높이는 늘리지 않는다
        .padding((22 - Self.side) / 2)
        .accessibilityLabel(words)
    }
}

/// 왼쪽부터 놓고 넘치면 다음 줄로.
struct Flow: Layout {
    var spacing: CGFloat

    func sizeThatFits(proposal: ProposedViewSize, subviews: Subviews, cache: inout ()) -> CGSize {
        let spots = place(subviews, in: proposal.width ?? .infinity)
        return CGSize(width: spots.map(\.maxX).max() ?? 0, height: spots.map(\.maxY).max() ?? 0)
    }

    func placeSubviews(in bounds: CGRect, proposal: ProposedViewSize, subviews: Subviews, cache: inout ()) {
        for (view, spot) in zip(subviews, place(subviews, in: bounds.width)) {
            view.place(at: CGPoint(x: bounds.minX + spot.minX, y: bounds.minY + spot.minY), proposal: ProposedViewSize(spot.size))
        }
    }

    private func place(_ subviews: Subviews, in width: CGFloat) -> [CGRect] {
        var (x, y, tall) = (CGFloat.zero, CGFloat.zero, CGFloat.zero)
        return subviews.map { view in
            let wanted = view.sizeThatFits(.unspecified)
            let size = CGSize(width: min(wanted.width, width), height: wanted.height)
            if x > 0, x + size.width > width { (x, y, tall) = (0, y + tall + spacing, 0) }
            defer { (x, tall) = (x + size.width + spacing, max(tall, size.height)) }
            return CGRect(origin: CGPoint(x: x, y: y), size: size)
        }
    }
}
