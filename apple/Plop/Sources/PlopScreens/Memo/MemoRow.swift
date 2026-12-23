import PlopData
import PlopDesign
import PlopStore
import SwiftUI

/// 메모 한 줄: 작은 그림이나 갈래, 이름과 한 줄, 끝에 알림과 고정.
struct MemoRow: View {
    let memo: Memo
    let hand: Hand
    @Environment(Plop.self) private var plop
    @Environment(\.go) private var go
    @Environment(\.here) private var here
    @Environment(\.openURL) private var open

    var body: some View {
        if hand.deed(on: memo.id) == .rename {
            RenameField(memo.title, done: hand.drop) { plop.rename(memo: memo.id, $0) }
        } else {
            Row(memo.title, sub: sub, chosen: hand.picked?.contains(memo.id) ?? (here == .memo(memo.id)), action: press) { lead } tail: { tail }
                .heldMenu { MemoMenu(memo: memo, plop: plop, open: open, rename: { hand.take(memo.id, .rename) }) { hand.take(memo.id, $0) }.groups }
                .popup(hand.isOpen(on: memo.id)) { MemoPanel(memo: memo, deed: hand.deed(on: memo.id)) }
                .slides(.leading) { pin }
                .slides(.trailing) { put }
        }
    }

    private func press() {
        if hand.picked == nil { go(.memo(memo.id)) } else { hand.toggle(memo.id) }
    }

    private var sub: String? {
        if memo.state == .reading { return say("읽고 있어요") }
        return memo.applied?.summary ?? memo.line ?? memo.source
    }

    @ViewBuilder private var lead: some View {
        if let picked = hand.picked { PickMark(on: picked.contains(memo.id)) } else { MemoFace(memo: memo) }
    }

    private var tail: some View {
        HStack(spacing: Space.small) {
            if memo.reminder != nil { Glyph(.bell, 11).foregroundStyle(Tone.trace).accessibilityLabel(say("알려 드리기로 했어요")) }
            if memo.isPinned { Glyph(.pin, 11).foregroundStyle(Tone.trace).accessibilityLabel(say("고정")) }
            if memo.state == .reading {
                PlopDesign.Mark.running
            } else if memo.isFresh {
                PlopDesign.Mark.fresh.accessibilityLabel(say("새로 적어 둔 생각이 있어요"))
            }
        }
    }

    private var pin: some View {
        Button { plop.pin(memo: memo.id, !memo.isPinned) } label: {
            Label(memo.isPinned ? say("고정 풀기") : say("고정"), systemImage: memo.isPinned ? "pin.slash" : "pin")
        }
        .tint(Color(white: 0.4))
    }

    @ViewBuilder private var put: some View {
        if memo.state == .folded {
            Button { plop.press(memo: memo.id, .unfold) } label: { Label(say("다시 담기"), systemImage: "arrow.uturn.backward") }.tint(Color(white: 0.4))
        } else {
            Button { plop.fold(memos: [memo.id]) } label: { Label(say("보관"), systemImage: "archivebox") }.tint(Color(white: 0.4))
        }
        Button { plop.delete(memos: [memo.id]) } label: { Label(say("지우기"), systemImage: "trash") }.tint(Color(white: 0.24))
    }
}

/// 줄 앞의 네모: 그림이 있으면 그림, 없으면 갈래의 그림.
struct MemoFace: View {
    private let icon: Icon
    private let picture: String?
    @State private var isLost = false

    init(icon: Icon, picture: String?) {
        self.icon = icon
        self.picture = picture
    }

    init(memo: Memo) {
        self.init(icon: memo.kind.icon, picture: memo.files.first { $0.kind == .image }?.media?.path)
    }

    var body: some View {
        if let picture, !isLost {
            Photo(picture, width: side, height: side, radius: Round.small) { isLost = true }
        } else {
            Glyph(icon, pick(14, 17)).foregroundStyle(Tone.muted)
                .frame(width: side, height: side)
                .background(Tone.fill, in: RoundedRectangle(cornerRadius: Round.small, style: .continuous))
        }
    }

    private let side: CGFloat = pick(34, 40)
}

nonisolated extension Memo.Kind {
    var icon: Icon {
        switch self {
        case .youtube: .camera
        case .instagram, .pinterest: .photo
        case .web: .link
        case .note: .memo
        }
    }
}

/// 메모에 하는 것. 줄의 메뉴와 메모 화면의 메뉴가 같다.
struct MemoMenu {
    let memo: Memo
    let plop: Plop
    let open: OpenURLAction
    let rename: () -> Void
    /// 옆에 판을 하나 더 띄워야 하는 것(알릴 때, 프로젝트).
    let ask: (Hand.Deed) -> Void
    /// 보관하거나 지운 뒤에 갈 데(메모 화면에서 했을 때).
    var gone: () -> Void = {}

    var groups: [[MenuItem]] {
        [
            [
                MenuItem(memo.isPinned ? say("고정 풀기") : say("고정"), memo.isPinned ? .unpin : .pin) { plop.pin(memo: memo.id, !memo.isPinned) },
                MenuItem(say("이름 바꾸기"), .rename, action: rename),
                MenuItem(say("프로젝트에 잇기"), .project) { ask(.move) },
            ],
            time + (memo.url.map { url in [MenuItem(say("원본 열기"), .open) { open(url) }] } ?? []) + look,
            put,
        ]
    }

    private var isLive: Bool { ![.applied, .folded].contains(memo.state) }

    private var time: [MenuItem] {
        guard isLive else { return [] }
        return memo.reminder == nil
            ? [MenuItem(say("나중에 알려 주기"), .bell) { ask(.later) }]
            : [MenuItem(say("알림 빼기"), .mute) { plop.press(memo: memo.id, .unremind) }]
    }

    private var look: [MenuItem] {
        isLive && memo.state != .reading ? [MenuItem(say("다시 읽어 보기"), .retry) { plop.press(memo: memo.id, .relook) }] : []
    }

    private var put: [MenuItem] {
        [
            memo.state == .folded
                ? MenuItem(say("다시 담기"), .undo) { plop.press(memo: memo.id, .unfold) }
                : MenuItem(say("보관"), .archive) {
                    plop.fold(memos: [memo.id])
                    gone()
                },
            MenuItem(say("지우기"), .trash) {
                plop.delete(memos: [memo.id])
                gone()
            },
        ]
    }
}

/// 메뉴에서 이어지는 판.
struct MemoPanel: View {
    let memo: Memo
    let deed: Hand.Deed?
    @Environment(Plop.self) private var plop

    var body: some View {
        switch deed {
        case .later: LaterMenu { plop.remind(memo: memo.id, at: $0) }
        case .move: ProjectMenu(now: memo.project) { plop.set(project: $0, memo: memo.id) }
        default: EmptyView()
        }
    }
}

/// plop 이 먼저 해 보자고 하는 메모. 목록의 맨 위에서 그 자리에서 답한다.
struct MemoOffer: View {
    let memo: Memo
    @Environment(\.go) private var go

    var body: some View {
        Card(pad: Space.large) {
            VStack(alignment: .leading, spacing: Space.medium) {
                Button { go(.memo(memo.id)) } label: {
                    VStack(alignment: .leading, spacing: Space.tight) {
                        Text(say("plop 의 제안")).type(.sub).foregroundStyle(Tone.faint)
                        Text(memo.title).type(.row, .semibold).foregroundStyle(Tone.strong)
                        if let line = memo.step ?? memo.line { Text(line).type(.sub).foregroundStyle(Tone.muted) }
                    }
                    .multilineTextAlignment(.leading)
                    .frame(maxWidth: .infinity, alignment: .leading)
                    .contentShape(Rectangle())
                }
                .buttonStyle(DimStyle())
                MemoActs(memo: memo, size: .small)
            }
        }
    }
}

/// 지금 이 메모에 할 만한 것. 으뜸은 하나뿐이다.
struct MemoActs: View {
    let memo: Memo
    var size: GlassButton.Size = .regular
    @Environment(Plop.self) private var plop
    @Environment(\.go) private var go
    @State private var isTiming = false

    var body: some View {
        let items = items
        if !items.isEmpty {
            ActRow(items: items, size: size).popup($isTiming) { LaterMenu { plop.remind(memo: memo.id, at: $0) } }
        }
    }

    private var items: [ActRow.Item] {
        switch memo.state {
        case .reading: []
        case .folded: [.init(id: "keep", label: say("다시 담기"), role: .main) { plop.press(memo: memo.id, .unfold) }]
        case .applied: done
        case .kept, .out: fresh
        }
    }

    private var done: [ActRow.Item] {
        var out: [ActRow.Item] = [.init(id: "back", label: say("적용 되돌리기"), role: .side) { plop.press(memo: memo.id, .unapply) }]
        if let thread = memo.thread { out.append(.init(id: "thread", label: say("스레드 보기"), role: .main) { go(.thread(thread)) }) }
        return out
    }

    private var fresh: [ActRow.Item] {
        var out: [ActRow.Item] = []
        if memo.state == .out { out.append(.init(id: "later", label: say("나중에"), role: .side) { plop.press(memo: memo.id, .later) }) }
        let canApply = !memo.isMine && memo.step != nil
        if memo.reminder == nil {
            out.append(.init(id: "remind", label: say("알려 주기"), role: canApply ? .near : .main) { isTiming = true })
        } else {
            out.append(.init(id: "unremind", label: say("알림 빼기"), role: .side) { plop.press(memo: memo.id, .unremind) })
        }
        if canApply {
            out.append(.init(id: "apply", label: memo.act ?? say("적용하기"), role: .main) { plop.tell(memo: API.apply(memo: memo.id)) })
        }
        return out
    }
}
