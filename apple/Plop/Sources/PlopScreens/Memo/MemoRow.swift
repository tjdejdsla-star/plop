import PlopData
import PlopDesign
import PlopStore
import SwiftUI

/// 메모 한 줄: 이름과 한 줄 생각, 붙인 사진, 오른쪽 끝에 알릴 날과 지금 어떤지.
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
            RowButton(chosen: hand.picked?.contains(memo.id) ?? (here == .memo(memo.id)), action: press) { face }
                .liftedRow()
                .heldMenu { menu }
                .popup(hand.isOpen(on: memo.id)) { MemoPanel(memo: memo, deed: hand.deed(on: memo.id)) }
                .slides(memo.title) { hand.picked == nil ? acts : [] }
        }
    }

    private var face: some View {
        MemoLine(title: memo.title, sub: sub, pictures: memo.files.filter { $0.kind == .image }.compactMap { $0.media?.path }) {
            if memo.isPinned { Glyph(.pin, 11).foregroundStyle(Tone.trace).accessibilityLabel(say("고정")) }
            if let day { Text(day).type(.tag).foregroundStyle(Tone.faint).fixedSize() }
        } tail: {
            if let picked = hand.picked {
                PickMark(on: picked.contains(memo.id))
            } else if MemoDot.shows(memo) {
                MemoDot(memo: memo).frame(width: 14, height: 22)
            }
        }
    }

    private func press() {
        if hand.picked == nil { go(.memo(memo.id)) } else { hand.toggle(memo.id) }
    }

    private var sub: String? {
        if memo.state == .reading { return say("읽고 있어요") }
        return memo.applied?.summary ?? memo.line ?? memo.source
    }

    private var day: String? { memo.reminder.map { $0.day(in: plop) } }

    private var menu: [[MenuItem]] {
        MemoMenu(memo: memo, plop: plop, open: open, rename: { hand.take(memo.id, .rename) }) { hand.take(memo.id, $0) }.groups
            + [[MenuItem(say("여러 개 고르기"), .check) { hand.picked = [memo.id] }]]
    }

    private var acts: [SlideAct] {
        var acts = [SlideAct(memo.isPinned ? say("고정 해제") : say("고정"), memo.isPinned ? .unpin : .pin) { plop.pin(memo: memo.id, !memo.isPinned) }]
        if let url = memo.url { acts.append(SlideAct(say("원본"), .out) { Inside.open(url, or: open) }) }
        if memo.state == .folded {
            acts.append(SlideAct(say("다시 담기"), .unarchive) { plop.press(memo: memo.id, .unfold) })
        } else if memo.state != .applied {
            acts.append(SlideAct(say("보관"), .archive) { plop.fold(memos: [memo.id]) })
        }
        return acts + [SlideAct(say("삭제"), .trash, isDanger: true) { plop.delete(memos: [memo.id]) }]
    }
}

/// 메모 목록의 줄 모양. 글은 왼쪽 끝에서 시작하고 표시는 오른쪽 끝에 둔다.
struct MemoLine<Note: View, Tail: View>: View {
    let title: String
    let sub: String?
    var pictures: [String] = []
    @ViewBuilder let note: Note
    @ViewBuilder let tail: Tail

    var body: some View {
        HStack(alignment: .top, spacing: Space.small) {
            VStack(alignment: .leading, spacing: 4) {
                HStack(alignment: .firstTextBaseline, spacing: Space.small) {
                    Text(title).type(.row).foregroundStyle(Tone.strong).lineLimit(2).frame(maxWidth: .infinity, alignment: .leading)
                    note
                }
                if let sub { Text(sub).type(.sub).foregroundStyle(Tone.faint).lineLimit(2) }
                if !pictures.isEmpty {
                    HStack(spacing: 6) {
                        ForEach(pictures.prefix(4), id: \.self) { Photo($0, width: 40, height: 40, radius: 8) {} }
                        if pictures.count > 4 { Text("+\(pictures.count - 4)").type(.tag).foregroundStyle(Tone.faint) }
                    }
                    .padding(.top, 5)
                }
            }
            tail
        }
        .multilineTextAlignment(.leading)
        .padding(.horizontal, pick(10, Space.medium))
        .padding(.vertical, 8)
        .frame(minHeight: sub == nil ? Extent.row : Extent.rowTall, alignment: .leading)
    }
}

/// 지금 어떤 메모인지: 먼저 꺼낸 것은 채운 점, 읽는 중은 숨 쉬는 회색 점, 새 생각이 있으면 고리.
struct MemoDot: View {
    let memo: Memo
    /// 묶음의 줄에서는 담아 둔 것도 작은 점으로 세어 보인다.
    var keepsPlace = false

    /// 표시할 것이 있는지.
    static func shows(_ memo: Memo) -> Bool { memo.state == .out || memo.state == .reading || memo.isFresh }

    var body: some View {
        ZStack {
            if memo.state == .out {
                Circle().fill(Tone.strong).accessibilityLabel(say("plop 의 제안"))
            } else if memo.state == .reading {
                Circle().fill(Tone.faint).accessibilityLabel(say("읽는 중"))
            } else if memo.isFresh {
                Circle().strokeBorder(Tone.strong, lineWidth: 1.75).accessibilityLabel(say("새 생각"))
            } else if keepsPlace {
                Circle().fill(Tone.faint.opacity(0.6)).frame(width: 5, height: 5).accessibilityHidden(true)
            }
        }
        .frame(width: 9, height: 9)
    }
}

extension Memo.Reminder {
    /// 알릴 날의 짧은 말. 걸린 알림의 때를 고쳤을 수 있어 예약을 본다. 본체는 따로 정하지 않으면 내일 아침에 건다.
    @MainActor func day(in plop: Plop) -> String {
        guard let date = booking.flatMap({ id in plop.auto.bookings.first { $0.id == id } })?.nextAt, !Calendar.current.isDateInTomorrow(date) else {
            return say("내일 알림")
        }
        if Calendar.current.isDateInToday(date) { return say("오늘 알림") }
        return say("\(date.formatted(.dateTime.month(.wide).day())) 알림")
    }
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
    /// 이름만 고치는지 글까지 고치는지에 맞는 말.
    var renames = say("이름 바꾸기")
    /// 옆에 판을 하나 더 띄워야 하는 것(알릴 때).
    let ask: (ThreadDeed.Kind) -> Void
    /// 보관한 뒤에 갈 데(메모 화면에서 했을 때). 지운 것은 그 화면이 스스로 알아챈다.
    var gone: () -> Void = {}

    var groups: [[MenuItem]] {
        #if os(macOS)
        [usual, more]
        #else
        [use, change, put]
        #endif
    }

    #if os(macOS)
    /// 지금 Mac 앱의 줄과 차례 그대로.
    private var usual: [MenuItem] {
        var out: [MenuItem] = []
        if memo.state == .out { out.append(MenuItem(say("나중에"), .clock) { plop.press(memo: memo.id, .later) }) }
        if memo.state == .applied { out.append(MenuItem(say("적용 되돌리기"), .undo) { plop.press(memo: memo.id, .unapply) }) }
        if memo.state == .folded { out.append(MenuItem(say("다시 담기"), .unarchive) { plop.press(memo: memo.id, .unfold) }) }
        if memo.state != .reading { out.append(MenuItem(renames, .rename, action: rename)) }
        if [.kept, .out].contains(memo.state) { out.append(MenuItem(say("지금 다시 보기"), .retry) { plop.press(memo: memo.id, .relook) }) }
        if memo.state != .folded { out.append(MenuItem(say("보관"), .archive, action: fold)) }
        return out + [MenuItem(say("지우기"), .trash, isDanger: true) { plop.delete(memos: [memo.id]) }]
    }

    /// 새로 생긴 줄은 그 아래에.
    private var more: [MenuItem] {
        (isLive && memo.state != .reading ? remind : []) + [
            MenuItem(memo.isPinned ? say("고정 풀기") : say("고정"), memo.isPinned ? .unpin : .pin) { plop.pin(memo: memo.id, !memo.isPinned) },
            MenuItem(say("프로젝트에 잇기"), .project) { ask(.move) },
        ] + source
    }
    #endif

    private func fold() {
        plop.fold(memos: [memo.id])
        gone()
    }

    private var isLive: Bool { ![.applied, .folded].contains(memo.state) }

    private var use: [MenuItem] {
        guard isLive else { return memo.state == .applied ? [MenuItem(say("적용 되돌리기"), .undo) { plop.press(memo: memo.id, .unapply) }] : [] }
        guard memo.state != .reading else { return [] }
        let apply = memo.canApply ? [MenuItem(memo.act ?? say("적용하기"), .spark) { plop.tell(memo: API.apply(memo: memo.id)) }] : []
        return apply + remind
    }

    private var remind: [MenuItem] {
        guard memo.reminder == nil else { return [MenuItem(say("알림 취소"), .mute) { plop.press(memo: memo.id, .unremind) }] }
        return [
            MenuItem(say("내일 알려 주기"), .bell) { plop.tell(memo: API.remind(memo: memo.id, "")) },
            MenuItem(say("다른 때 알려 주기"), .calendar) { ask(.later) },
        ]
    }

    private var change: [MenuItem] {
        [
            MenuItem(renames, .rename, action: rename),
            MenuItem(memo.isPinned ? say("고정 풀기") : say("고정"), memo.isPinned ? .unpin : .pin) { plop.pin(memo: memo.id, !memo.isPinned) },
            MenuItem(say("프로젝트에 잇기"), .project, under: projects),
        ] + (isLive && memo.state != .reading ? [MenuItem(say("지금 다시 보기"), .retry) { plop.press(memo: memo.id, .relook) }] : [])
            + source
    }

    private var projects: [[MenuItem]] {
        [
            (plop.projects.cards.value ?? []).map { card in
                MenuItem(card.name, chosen: card.name == memo.project) { plop.set(project: card.name, memo: memo.id) }
            },
            [MenuItem(say("프로젝트 없음"), chosen: memo.project == nil) { plop.set(project: nil, memo: memo.id) }],
        ]
    }

    private var source: [MenuItem] { memo.url.map { url in [MenuItem(say("원본 열기"), .out) { Inside.open(url, or: open) }] } ?? [] }

    private var put: [MenuItem] {
        [
            memo.state == .folded
                ? MenuItem(say("다시 담기"), .unarchive) { plop.press(memo: memo.id, .unfold) }
                : MenuItem(say("보관"), .archive, action: fold),
            MenuItem(say("삭제"), .trash, isDanger: !isMac) { plop.delete(memos: [memo.id]) },
        ]
    }
}

extension Memo {
    /// plop 이 할 수 있는 걸음이 있나. 내가 몸으로 할 일이면 알려 주기만 한다.
    var canApply: Bool { !isMine && step != nil }
}

/// 메뉴에서 이어지는 판.
struct MemoPanel: View {
    let memo: Memo
    let deed: ThreadDeed.Kind?
    @Environment(Plop.self) private var plop

    var body: some View {
        if deed == .later { LaterMenu { plop.remind(memo: memo.id, at: $0) } }
    }
}
