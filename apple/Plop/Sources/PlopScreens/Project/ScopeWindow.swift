#if os(macOS)
import PlopData
import PlopDesign
import PlopStore
import SwiftUI

/// 쓰는 말을 어디로 보낼지 고르는 창. isNew 면 새 스레드 하나를 적어 두고 시작한다.
/// 고른 것은 지금 보고 있는 쓰는 칸(pen)에 놓인다. 스레드에 쓰던 말도 그 프로젝트의 방으로 갈 수 있다.
public struct ScopeWindow: View {
    private let project: String
    private let isNew: Bool
    private let pen: Pen
    private let close: () -> Void
    @State private var aims: [Aim]
    @Environment(Plop.self) private var plop

    public init(_ project: String, isNew: Bool, pen: Pen, close: @escaping () -> Void) {
        self.project = project
        self.isNew = isNew
        self.pen = pen
        self.close = close
        _aims = State(initialValue: isNew ? [Aim()] : pen.targets)
    }

    public var body: some View {
        SheetFrame(isNew ? say("새 스레드") : say("보낼 곳"), close: close) {
            VStack(alignment: .leading, spacing: 9) {
                Text(project).type(13, .medium).foregroundStyle(Tone.muted)
                ScopeList(project: project, aims: $aims)
            }
        } foot: {
            if isThread, !isNew { DeskPill(say("이 스레드만"), isBig: true) { choose([], in: nil) } }
            Spacer(minLength: 0)
            DeskPill(say("취소"), isBig: true, action: close)
            DeskPill(isNew ? say("입력하기") : say("선택 완료"), isMain: true, isBig: true) { choose(aims, in: isThread ? project : nil) }
                .disabled(!isReady)
        }
    }

    private var isThread: Bool { if case .thread = pen.target { true } else { false } }
    private var isReady: Bool { !(isNew && aims.isEmpty) && aims.fits(plop.threads.board.rooms[project] ?? []) }

    private func choose(_ aims: [Aim], in room: String?) {
        (pen.targets, pen.whole) = (aims, room)
        close()
        pen.isTyping = true
    }
}
#endif
