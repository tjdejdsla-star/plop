import PlopData
import PlopDesign
import PlopStore
import SwiftUI

/// 스레드 하나. 앞에 지금 상태, 이름과 한 줄, 끝에 맡은 AI.
struct ThreadRow: View {
    private let row: Bench
    private let sub: String?
    private let note: String?
    private let hand: Hand
    @Environment(Plop.self) private var plop
    @Environment(\.go) private var go
    @Environment(\.here) private var here
    @Environment(\.apart) private var apart

    /// 프로젝트로 묶은 목록이면 names 를 끈다. 이름이 이미 머리에 있다. dated 는 이름이 같은 줄이 또 있을 때.
    init(_ row: Bench, _ hand: Hand, names: Bool, dated: Bool = false) {
        self.row = row
        self.hand = hand
        let words = [names ? row.project : nil, row.line].compactMap(\.self)
        sub = words.isEmpty ? nil : words.joined(separator: " · ")
        note = dated ? row.updated.map { Moment.ago($0) } : nil
    }

    var body: some View {
        if hand.deed(on: row.id) == .rename {
            RenameField(row.title, done: hand.drop) { plop.rename(thread: row.id, $0) }
        } else {
            Row(row.title, sub: sub, note: note, chosen: isChosen, action: press) { lead } tail: { tail }
                .heldMenu { ThreadMenu(row: row, plop: plop, hand: hand, apart: apart).groups }
                .popup(hand.isOpen(on: row.id)) { ThreadPanel(row: row, deed: hand.deed(on: row.id)) }
                .slides(.leading) { pin }
                .slides(.trailing) { put }
                .draggable(Place.thread(row.id).url ?? URL(filePath: "/"))
        }
    }

    private var isChosen: Bool { hand.picked?.contains(row.id) ?? (here?.thread == row.id) }

    private func press() {
        if hand.picked == nil { go(.thread(row.id)) } else { hand.toggle(row.id) }
    }

    @ViewBuilder private var lead: some View {
        if let picked = hand.picked {
            PickMark(on: picked.contains(row.id))
        } else {
            // 끝난 스레드도 회색 점이라 표시의 이름("기다림")으로 읽으면 틀린다
            row.phase.mark.sign.accessibilityLabel(row.phase.name)
        }
    }

    private var tail: some View {
        HStack(spacing: Space.small) {
            if !row.draft.isEmpty { Glyph(.rename, 11).foregroundStyle(Tone.trace).accessibilityLabel(say("쓰다 만 말이 있어요")) }
            if let pull = row.pull { PullSign(pull) }
            if let worker = row.worker { EngineDot(worker.ai.dot, side: 7) }
        }
    }

    // MARK: 밀기

    private var pin: some View {
        Button { plop.pin(thread: row.id, !row.isPinned) } label: {
            Label(row.isPinned ? say("고정 풀기") : say("고정"), systemImage: row.isPinned ? "pin.slash" : "pin")
        }
        .tint(Color(white: 0.4))
    }

    @ViewBuilder private var put: some View {
        Button { plop.archive(threads: [row.id]) } label: { Label(say("보관"), systemImage: "archivebox") }.tint(Color(white: 0.4))
        Button { plop.delete(threads: [row.id]) } label: { Label(say("지우기"), systemImage: "trash") }.tint(Color(white: 0.24))
    }
}

/// GitHub 에 올려 둔 요청의 번호. 검사가 실패했으면 또렷하게.
struct PullSign: View {
    private let pull: PullTag

    init(_ pull: PullTag) { self.pull = pull }

    var body: some View {
        Text(verbatim: "#\(pull.id)")
            .type(.tag)
            .foregroundStyle(pull.checks == .fail ? Tone.strong : Tone.faint)
            .padding(.horizontal, 6)
            .frame(minHeight: 18)
            .background(Tone.fill, in: Capsule())
            .accessibilityLabel(words)
    }

    private var words: String {
        switch pull.checks {
        case .fail: say("올린 요청 \(pull.id)번, 검사 실패")
        case .running: say("올린 요청 \(pull.id)번, 검사하는 중")
        case .pass, .none: say("올린 요청 \(pull.id)번")
        }
    }
}

/// 여러 개 고를 때의 동그라미.
struct PickMark: View {
    let on: Bool

    var body: some View {
        ZStack {
            Circle().strokeBorder(Tone.trace, lineWidth: 1.25)
            Circle().fill(Tone.strong).overlay { Glyph(.check, 9, .bold).foregroundStyle(Tone.inverse) }.opacity(on ? 1 : 0)
        }
        .frame(width: 18, height: 18)
        .frame(width: PlopDesign.Mark.slot, height: PlopDesign.Mark.slot)
        .animation(Move.small, value: on)
        .accessibilityHidden(true)
    }
}

/// 줄이 그 자리에서 이름 쓰는 칸으로 바뀐다. Enter 로 남기고, 다른 데를 누르거나 esc 면 그대로 둔다.
struct RenameField: View {
    private let old: String
    private let done: () -> Void
    private let save: (String) -> Void
    @State private var text: String
    @State private var focus = true

    init(_ old: String, done: @escaping () -> Void, save: @escaping (String) -> Void) {
        self.old = old
        self.done = done
        self.save = save
        _text = State(initialValue: old)
    }

    var body: some View {
        Field($text, say("이름"), focus: $focus) {
            if text != old { save(text) }
            done()
        }
        .padding(.vertical, Space.tight)
        .onChange(of: focus) { if !focus { done() } }
        .onKeyPress(.escape) {
            done()
            return .handled
        }
    }
}
