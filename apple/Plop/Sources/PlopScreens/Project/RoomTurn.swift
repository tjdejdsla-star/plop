#if os(iOS)
import PlopData
import PlopDesign
import PlopStore
import PlopText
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
            RoomWater {
                if !text.isEmpty { Snippet(Writing(text)).textLook(.talk) } else if isWaiting { ThinkingDots() } else { Text(say("답을 멈췄어요")).type(.body) }
            }
        case .sent(_, let lines, _): RoomSent(lines: lines, ends: turn.ends, flow: flow, name: name)
        case .ask(_, let line, let text, let isOpen, let answer, _): RoomAsk(line: line, text: text, isOpen: isOpen, answer: answer)
        case .done:
            ForEach(turn.ends) { end in
                VStack(alignment: .leading, spacing: Space.small) {
                    RoomTail(line: end.line)
                    RoomEnd(end: end, words: (end.isGood ? say("끝났어요") : say("멈췄어요")) + (end.text.isEmpty ? "" : "\n" + end.text))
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
            .padding(.horizontal, 22)
            .padding(.vertical, 15)
            .background(Tone.fill, in: .bubble)
            .padding(.leading, 56)
    }
}

/// 물 말풍선. 테두리가 글의 자리보다 조금 바깥에 놓인다.
struct RoomWater<Content: View>: View {
    @ViewBuilder let content: Content

    var body: some View {
        VStack(alignment: .leading, spacing: 4) { content }
            .frame(minWidth: 36, alignment: .leading)
            .padding(.horizontal, 22)
            .padding(.vertical, 15)
            .waterPlate()
            .padding(.horizontal, -4)
            .padding(.top, -3)
            .padding(.bottom, Space.small)
            .frame(maxWidth: .infinity, alignment: .leading)
    }
}

/// 보내는 중이거나 아직 못 보낸 말.
struct RoomGoing: View {
    let sending: Sending
    @Environment(Plop.self) private var plop

    var body: some View {
        VStack(alignment: .trailing, spacing: 6) {
            RoomMine(text: sending.line.text).opacity(0.88)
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

/// 나눠 맡긴 것: 스레드마다 카드 하나, 그 스레드의 결과는 바로 아래.
private struct RoomSent: View {
    let lines: [Room.Line]
    let ends: [RoomFlow.End]
    let flow: RoomFlow
    let name: String
    @Environment(Plop.self) private var plop

    var body: some View {
        let known = Dictionary((plop.threads.board.rooms[name] ?? []).map { ($0.id, $0.phase.mark) }) { first, _ in first }
        VStack(alignment: .leading, spacing: 10) {
            ForEach(lines) { line in
                let end = ends.first { $0.line.id == line.id }, mark = known[line.id] ?? line.mark
                RoomCard(line: line, mark: mark, now: mark == .working ? flow.now[line.id] : flow.stopped.contains(line.id) ? say("멈춤") : nil)
                if let end { RoomEnd(end: end, words: RoomFlow.brief(end.text), isBrief: true) }
            }
            if lines.count > 1 {
                HStack(spacing: 14) {
                    Text(say("\(lines.count)개 가운데 \(finished)개 끝남")).type(.sub).monospacedDigit().foregroundStyle(Tone.faint)
                    if finished > 0 {
                        Button(action: gather) {
                            Text(say("결과 모아 묻기")).type(.sub, .medium).foregroundStyle(Tone.strong)
                                .frame(minHeight: Extent.touch).contentShape(Rectangle())
                        }
                        .buttonStyle(.plain)
                    }
                }
                .frame(minHeight: Extent.touch)
            }
        }
    }

    private var finished: Int { lines.count { $0.mark == .rest || $0.mark == .fresh } }

    private func gather() {
        let titles = lines.map { "“\($0.title)”" }.joined(separator: ", ")
        var line = Line(say("\(titles) 의 결과를 모아 한 번에 정리해 줘"), project: name)
        line.refs = lines.map { .thread($0.id) }
        plop.send(line)
    }
}

/// 맡긴 스레드 하나. 말풍선보다 조용한 칸이고, 누르면 그 스레드.
private struct RoomCard: View {
    let line: Room.Line
    /// 작업실이 아는 지금 상태.
    let mark: PlopData.Mark
    /// 지금 하는 것, 또는 멈췄다는 말.
    let now: String?
    @Environment(\.go) private var go

    var body: some View {
        Button { go(.thread(line.id)) } label: {
            HStack(spacing: Space.medium) {
                VStack(alignment: .leading, spacing: 1) {
                    Text(line.title).type(.sub, .medium).foregroundStyle(Tone.strong).lineLimit(2).multilineTextAlignment(.leading)
                    if let now { Text(now).type(.tag, .regular).foregroundStyle(Tone.faint).lineLimit(1) }
                }
                Spacer(minLength: 6)
                mark.sign
                Glyph(.next, 10, .semibold).foregroundStyle(Tone.faint.opacity(0.6))
            }
            .padding(.leading, 12)
            .padding(.trailing, 14)
            .padding(.vertical, 8)
            .frame(maxWidth: 320, minHeight: 46, alignment: .leading)
            .background(Tone.fill.opacity(0.6), in: shape)
            .contentShape(shape)
        }
        .buttonStyle(.plain)
        .padding(.leading, -5)
        .accessibilityHint(say("스레드를 열어요"))
    }

    private var shape: RoundedRectangle { RoundedRectangle(cornerRadius: 14, style: .continuous) }
}

/// 스레드가 끝낸 것. 누르면 그 결과.
private struct RoomEnd: View {
    let end: RoomFlow.End
    let words: String
    /// 카드 바로 아래의 한 줄. 파일 수를 밑에 적는다.
    var isBrief = false
    @Environment(\.go) private var go

    var body: some View {
        Button {
            if let job = end.job { go(.result(job)) } else if end.line.id > 0 { go(.thread(end.line.id)) }
        } label: {
            RoomWater {
                Text(words.isEmpty ? (end.isGood ? say("끝났어요") : say("멈췄어요")) : words)
                    .type(.body).foregroundStyle(Tone.strong).multilineTextAlignment(.leading)
                if isBrief, end.files > 0 { Text(say("파일 \(end.files)개")).type(.tag, .regular).foregroundStyle(Tone.faint) }
            }
            .contentShape(Rectangle())
        }
        .buttonStyle(.plain)
        .accessibilityHint(say("결과를 열어요"))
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
            Text("\(line.title): \(answer ?? say("답했어요"))").type(.sub).foregroundStyle(Tone.faint).lineLimit(2)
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
            Text(text).font(TypeStep.body.font()).foregroundStyle(Tone.strong).fixedSize(horizontal: false, vertical: true)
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
