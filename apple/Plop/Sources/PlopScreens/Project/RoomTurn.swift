#if os(iOS)
import PlopData
import PlopDesign
import PlopStore
import PlopText
import PlopWater
import SwiftUI

/// 방에서 오간 것 하나.
struct RoomTurn: View {
    let turn: RoomFlow.Turn
    let flow: RoomFlow
    let name: String

    var body: some View {
        switch turn.item {
        case .said(_, let text, _, let isHome):
            VStack(alignment: .trailing, spacing: 6) {
                if isHome { Text(say("plop 첫 화면에서")).type(.sub).foregroundStyle(Tone.faint) }
                RoomMine(text: text)
            }
            .frame(maxWidth: .infinity, alignment: .trailing)
        case .reply(_, let text, let isWaiting, _):
            if text.isEmpty, isWaiting { RoomWait() } else {
                RoomWater { if text.isEmpty { Text(say("답변 중단")).type(.body) } else { Snippet(Writing(text)).textLook(.talk) } }
            }
        case .sent(_, let lines, _, let receipt, _): RoomSent(lines: lines, receipt: receipt, ends: turn.ends, flow: flow, name: name)
        case .ask(_, let line, let text, let isOpen, let answer, _): RoomAsk(line: line, text: text, isOpen: isOpen, answer: answer)
        case .done:
            ForEach(turn.ends) { end in
                VStack(alignment: .leading, spacing: Space.small) {
                    RoomTail(line: end.thread)
                    RoomEnd(end: end, words: end.whole)
                }
            }
        case .started, .step: EmptyView()
        }
    }
}

/// 내가 한 말.
struct RoomMine: View {
    let text: String

    var body: some View {
        Text(text)
            .type(.body)
            .foregroundStyle(Tone.strong)
            .textSelection(.enabled)
            .minePlate()
            .padding(.leading, TalkSize.mine)
    }
}

/// 물 말풍선. 테두리가 글의 자리보다 조금 바깥에 놓인다.
struct RoomWater<Content: View>: View {
    @ViewBuilder let content: Content

    var body: some View {
        VStack(alignment: .leading, spacing: 4) { content }
            .frame(minWidth: 36, alignment: .leading)
            .padding(.horizontal, TalkSize.side)
            .padding(.vertical, TalkSize.words)
            .waterPlate()
            .padding(.horizontal, -TalkSize.out)
            .padding(.top, -3)
            .padding(.bottom, Space.small)
            .frame(maxWidth: .infinity, alignment: .leading)
    }
}

/// 아직 한 글자도 오지 않은 답: 판 없이 물방울 셋만.
struct RoomWait: View {
    var body: some View {
        WaterTrio(paper: Tone.page)
            .padding(.vertical, Space.small)
            .accessibilityElement(children: .ignore)
            .accessibilityLabel(say("답을 준비하는 중"))
    }
}

/// 보내는 중이거나 아직 못 보낸 말.
struct RoomGoing: View {
    let sending: Sending
    @Environment(Plop.self) private var plop

    var body: some View {
        VStack(alignment: .trailing, spacing: 6) {
            RoomMine(text: sending.line.shown).opacity(0.88)
            if case .failed(let why) = sending.state {
                Text(why).type(.sub).foregroundStyle(Tone.faint)
                HStack(spacing: Space.small) {
                    GlassButton(say("지우기"), size: .small) { plop.discard(sending.id) }
                    GlassButton(say("다시 보내기"), .retry, size: .small) { plop.resend(sending.id) }
                }
            } else if sending.state == .waiting {
                Text(say("이어지면 보낼게요")).type(.sub).foregroundStyle(Tone.faint)
            }
        }
        .frame(maxWidth: .infinity, alignment: .trailing)
    }
}

extension Sending {
    var hasFailed: Bool { if case .failed = state { true } else { false } }
}

/// 나눠 맡긴 것: 스레드마다 카드 하나, 그 스레드의 결과는 바로 아래. 골라 맡긴 것이면 맨 아래에 영수증.
private struct RoomSent: View {
    let lines: [Room.Line]
    let receipt: Receipt?
    let ends: [RoomFlow.End]
    let flow: RoomFlow
    let name: String
    @Environment(Plop.self) private var plop
    @Environment(\.go) private var go

    var body: some View {
        let known = Dictionary((plop.threads.board.rooms[name] ?? []).map { ($0.id, $0.phase) }) { first, _ in first }
        VStack(alignment: .leading, spacing: 10) {
            ForEach(lines) { line in
                let phase = known[line.id] ?? line.phase
                RoomCard(line: line, phase: phase, note: flow.note(line.id, phase, job: receipt?.parts.first { $0.thread == line.id }?.id))
                if let end = ends.first(where: { $0.thread.id == line.id }) { RoomEnd(end: end, words: end.line.isEmpty ? end.whole : end.line, small: end.small) }
            }
            if let receipt { foot(receipt) }
        }
    }

    private func foot(_ receipt: Receipt) -> some View {
        HStack(spacing: 14) {
            Button { go(.receipt(receipt.id, in: name)) } label: {
                HStack(spacing: 5) {
                    Text(say("요청 #\(receipt.id) · \(receipt.done)/\(receipt.parts.count)")).monospacedDigit()
                    Glyph(.next, 10)
                }
                .type(13)
                .foregroundStyle(Tone.faint)
                .frame(minHeight: Extent.touch)
                .contentShape(Rectangle())
            }
            .accessibilityLabel(say("요청 \(receipt.id), 결과 \(receipt.parts.count)개 중 \(receipt.done)개, 세부 내용"))
            if receipt.done > 0 {
                Button { plop.gather(receipt.id, in: name) } label: {
                    Text(say("결과 모아 묻기")).type(13, .medium).foregroundStyle(Tone.strong).frame(minHeight: Extent.touch).contentShape(Rectangle())
                }
            }
        }
        .buttonStyle(PressStyle())
    }
}

/// 맡긴 스레드 하나. 말풍선보다 조용한 칸이고, 누르면 그 스레드.
private struct RoomCard: View {
    let line: Room.Line
    /// 작업실이 아는 지금 상태.
    let phase: Bench.Phase
    let note: String?
    @Environment(\.go) private var go

    var body: some View {
        Button { go(.thread(line.id)) } label: {
            HStack(spacing: Space.medium) {
                VStack(alignment: .leading, spacing: 1) {
                    Text(line.title).type(.sub, .medium).foregroundStyle(Tone.strong).lineLimit(2).multilineTextAlignment(.leading)
                    if let note { Text(note).type(12).foregroundStyle(Tone.faint).lineLimit(1) }
                }
                Spacer(minLength: 6)
                phase.treeMark
                Glyph(.next, 10, .semibold).foregroundStyle(Tone.faint.opacity(0.6))
            }
            .padding(.leading, 12)
            .padding(.trailing, 14)
            .padding(.vertical, 8)
            .frame(maxWidth: 320, minHeight: 46, alignment: .leading)
            .background(Tone.fill.opacity(0.6), in: shape)
            .contentShape(shape)
        }
        .buttonStyle(PressStyle())
        .padding(.leading, -5)
        .accessibilityValue(phase == .done ? "" : phase.name)
        .accessibilityHint(say("스레드 열기"))
    }

    private var shape: RoundedRectangle { RoundedRectangle(cornerRadius: 14, style: .continuous) }
}

/// 스레드가 끝낸 것. 누르면 그 결과.
private struct RoomEnd: View {
    let end: RoomFlow.End
    let words: String
    var small: String?
    @Environment(\.go) private var go

    var body: some View {
        Button {
            if let job = end.job { go(.result(job)) } else if end.thread.id > 0 { go(.thread(end.thread.id)) }
        } label: {
            RoomWater {
                Text(words).type(.body).foregroundStyle(Tone.strong).multilineTextAlignment(.leading)
                if let small { Text(small).type(12).foregroundStyle(Tone.faint) }
            }
            .contentShape(Rectangle())
        }
        .buttonStyle(PressStyle())
        .accessibilityHint(say("세부 내용 보기"))
    }
}

/// 말풍선 위의 꺾인 꼬리와 그 말이 온 스레드의 이름. 누르면 그 스레드.
private struct RoomTail: View {
    let line: Room.Line
    @Environment(\.go) private var go

    var body: some View {
        if line.id > 0 {
            Button { go(.thread(line.id)) } label: {
                HStack(spacing: 6) {
                    Hook().stroke(Tone.faint.opacity(0.6), style: StrokeStyle(lineWidth: 1.6, lineCap: .round)).frame(width: 14, height: 12).offset(y: 3)
                    Text(line.title).type(.tag, .regular).foregroundStyle(Tone.faint).lineLimit(1)
                }
                .padding(.leading, 22)
                .padding(.bottom, 2)
                .contentShape(Rectangle())
            }
            .buttonStyle(.plain)
            .accessibilityLabel(say("\(line.title)에서 온 말, 스레드 열기"))
        }
    }

    /// 아래에서 올라와 오른쪽으로 눕는 선.
    private nonisolated struct Hook: Shape {
        func path(in box: CGRect) -> Path {
            Path { path in
                path.move(to: CGPoint(x: box.width * 0.13, y: box.height * 0.93))
                path.addQuadCurve(to: CGPoint(x: box.width * 0.75, y: box.height * 0.19), control: CGPoint(x: box.width * 0.16, y: box.height * 0.27))
            }
            .offsetBy(dx: box.minX, dy: box.minY)
        }
    }
}

/// 스레드가 물은 것. 답은 그 스레드에서 하고, 길게 누르면 여기서도 할 수 있다.
private struct RoomAsk: View {
    let line: Room.Line
    let text: String
    let isOpen: Bool
    let answer: String?
    @State private var isHere = false
    @Environment(Plop.self) private var plop
    @Environment(\.go) private var go

    var body: some View {
        if !isOpen {
            Text("\(line.title): \(answer ?? say("답변함"))").type(.sub).foregroundStyle(Tone.faint).lineLimit(2)
        } else {
            VStack(alignment: .leading, spacing: Space.small) {
                RoomTail(line: line)
                if isHere, let turn { TurnCard(turn, .small) } else { ask }
            }
        }
    }

    private var turn: Turn? { plop.work.turns.first { $0.thread == line.id } }

    private var ask: some View {
        VStack(alignment: .leading, spacing: 10) {
            HStack(spacing: Space.small) {
                PlopDesign.Mark.turn.frame(width: 20, height: 20)
                Text(say("내 차례")).type(.sub, .medium).foregroundStyle(Tone.faint)
            }
            Text(text).font(TypeStep.body.font()).tracking(0).lineSpacing(0).foregroundStyle(Tone.strong).fixedSize(horizontal: false, vertical: true)
            if line.id > 0 { GlassButton(say("스레드에서 답장")) { go(.thread(line.id)) }.frame(maxWidth: .infinity, alignment: .trailing) }
        }
        .padding(Space.large)
        .frame(maxWidth: .infinity, alignment: .leading)
        .background(Tone.fill, in: .bubble)
        .contentShape(.bubble)
        .heldMenu {
            [
                [MenuItem(say("스레드 열기"), .talk) { go(.thread(line.id)) }]
                    + (turn == nil ? [] : [MenuItem(say("여기서 답하기"), .reply) { withAnimation(Move.small) { isHere = true } }])
            ]
        }
    }
}
#endif
