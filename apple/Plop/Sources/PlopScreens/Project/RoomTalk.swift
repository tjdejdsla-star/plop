import PlopData
import PlopDesign
import PlopStore
import PlopText
import SwiftUI

/// 이 프로젝트에서 나눈 말과, 스레드들이 한 일.
struct RoomTalk: View {
    let name: String
    @Environment(Plop.self) private var plop
    /// 더 불러온 앞의 것들.
    @State private var before: [Room] = []
    @State private var hasMore: Bool?
    @State private var loading = false

    var body: some View {
        Loaded(plop.projects.room(name)) { page in
            let sending = plop.projects.sending[name] ?? []
            if page.items.isEmpty, sending.isEmpty {
                Blank(say("아직 나눈 말이 없어요"), .talk, sub: say("궁금한 것을 묻거나 할 일을 적어 보세요")).frame(maxHeight: .infinity, alignment: .top)
            } else {
                Column(gap: Space.medium) {
                    if hasMore ?? page.hasMore, let first = (before.first ?? page.items.first)?.at { more(than: first) }
                    ForEach(before + page.items) { RoomLine(item: $0, name: name) }
                    ForEach(sending) { RoomSending(sending: $0) }
                }
                .defaultScrollAnchor(.bottom)
            }
        }
    }

    private func more(than first: Date) -> some View {
        GlassButton(loading ? say("불러오는 중") : say("이전 내용 보기"), .history, size: .small) {
            loading = true
            Task {
                if let page = await plop.projects.older(name, than: first) {
                    let known = Set(before.map(\.id))
                    before = page.items.filter { !known.contains($0.id) } + before
                    hasMore = page.hasMore && !page.items.isEmpty
                }
                loading = false
            }
        }
        .disabled(loading)
        .frame(maxWidth: .infinity)
    }
}

extension Room {
    var at: Date? {
        switch self {
        case .said(_, _, let at, _), .reply(_, _, _, let at), .sent(_, _, let at), .started(_, _, let at), .step(_, _, _, _, _, let at),
            .ask(_, _, _, _, _, let at), .done(_, _, _, _, _, _, let at):
            at
        }
    }
}

/// 오간 것 하나.
private struct RoomLine: View {
    let item: Room
    let name: String
    @Environment(\.go) private var go

    var body: some View {
        switch item {
        case .said(_, let text, _, _): Mine(text: text)
        case .reply(_, let text, let isWaiting, _):
            if isWaiting, text.isEmpty { ThinkingDots() } else { Reply(text: text) }
        case .sent(_, let lines, _): SentCard(lines: lines, name: name)
        case .started(_, let line, _): quiet(line, say("시작했어요"))
        case .step(_, let line, let text, let index, let count, _): quiet(line, count > 1 ? "\(text) (\(index)/\(count))" : text)
        case .ask(_, let line, let text, let isOpen, let answer, _): AskCard(line: line, text: text, isOpen: isOpen, answer: answer)
        case .done(_, let line, let job, let text, let isGood, let files, _):
            DoneCard(line: line, job: job, text: text, isGood: isGood, files: files)
        }
    }

    private func quiet(_ line: Room.Line, _ text: String) -> some View {
        HStack(alignment: .firstTextBaseline, spacing: Space.small) {
            ThreadName(line: line)
            Text(text).type(.sub).foregroundStyle(Tone.faint).lineLimit(1)
            Spacer(minLength: 0)
        }
    }
}

/// 누르면 그 스레드로 가는 파란 이름.
private struct ThreadName: View {
    let line: Room.Line
    @Environment(\.go) private var go

    var body: some View {
        Button { go(.thread(line.id)) } label: {
            Text(line.title).type(.sub, .semibold).foregroundStyle(line.id > 0 ? Tone.thread : Tone.muted).lineLimit(1)
                .frame(minHeight: Extent.touch).contentShape(Rectangle())
        }
        .buttonStyle(.plain)
        .disabled(line.id == 0)
    }
}

private struct Mine: View {
    let text: String

    var body: some View {
        Text(text)
            .foregroundStyle(Tone.strong)
            .textSelection(.enabled)
            .padding(.horizontal, Space.large)
            .padding(.vertical, 10)
            .background(Tone.fill, in: .bubble)
            .frame(maxWidth: 560, alignment: .trailing)
            .padding(.leading, Space.huge)
            .frame(maxWidth: .infinity, alignment: .trailing)
    }
}

private struct Reply: View {
    let text: String

    var body: some View { Snippet(Writing(text)).frame(maxWidth: .infinity, alignment: .leading).padding(.trailing, Space.wide) }
}

/// 보내는 중이거나 아직 못 보낸 말.
struct RoomSending: View {
    let sending: Sending
    @Environment(Plop.self) private var plop

    var body: some View {
        VStack(alignment: .trailing, spacing: Space.tight) {
            #if os(macOS)
            Text(sending.line.text).modifier(MinePlate()).opacity(0.6)
            #else
            Mine(text: sending.line.text).opacity(0.6)
            #endif
            if case .failed(let why) = sending.state {
                HStack(spacing: Space.small) {
                    Text(why).type(.sub).foregroundStyle(Tone.faint)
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

/// 나눠 맡긴 것. 모두 끝나면 결과를 모아 달라고 물을 수 있다.
private struct SentCard: View {
    let lines: [Room.Line]
    let name: String
    @Environment(Plop.self) private var plop
    @Environment(\.go) private var go

    var body: some View {
        let finished = lines.count { $0.mark == .rest || $0.mark == .fresh }
        VStack(alignment: .leading, spacing: 0) {
            if lines.count > 1 {
                HStack(spacing: Space.medium) {
                    Text(say("\(lines.count)개 가운데 \(finished)개 끝남")).type(.sub, .medium).foregroundStyle(Tone.muted)
                    Steps(done: finished, of: lines.count, running: finished < lines.count).frame(maxWidth: 120)
                    Spacer(minLength: 0)
                }
                .padding(.horizontal, Space.large).padding(.top, Space.medium)
            }
            ForEach(lines) { line in
                Row(line.title, sub: line.isNew ? say("새 스레드") : nil, action: { go(.thread(line.id)) }) { line.mark.sign } tail: { EmptyView() }
            }
            .rowInk(Tone.thread)
            .padding(Space.tight)
            if lines.count > 1, finished == lines.count {
                GlassButton(say("결과 모아 묻기"), .spark, size: .small, action: gather).padding([.horizontal, .bottom], Space.medium)
            }
        }
        .plate()
    }

    private func gather() {
        let titles = lines.map { "“\($0.title)”" }.joined(separator: ", ")
        var line = Line(say("\(titles) 의 결과를 모아 한 번에 정리해 줘"), project: name)
        line.refs = lines.map { .thread($0.id) }
        plop.send(line)
    }
}

private struct AskCard: View {
    let line: Room.Line
    let text: String
    let isOpen: Bool
    let answer: String?
    @Environment(Plop.self) private var plop
    @Environment(\.go) private var go

    var body: some View {
        if isOpen, let turn = plop.work.turns.first(where: { $0.thread == line.id }) { TurnCard(turn, .small) } else { card }
    }

    private var card: some View {
        Card {
            HStack(spacing: Space.medium) {
                VStack(alignment: .leading, spacing: 2) {
                    HStack(spacing: 6) {
                        if isOpen { PlopDesign.Mark.turn }
                        ThreadName(line: line)
                    }
                    Text(text).foregroundStyle(Tone.text).lineLimit(3)
                    if let answer { Text(answer).type(.sub).foregroundStyle(Tone.faint) }
                }
                Spacer(minLength: 0)
                if isOpen { GlassButton(say("스레드에서 답하기"), size: .small) { go(.thread(line.id)) } }
            }
        }
    }
}

private struct DoneCard: View {
    let line: Room.Line
    let job: Int?
    let text: String
    let isGood: Bool
    let files: Int
    @Environment(\.go) private var go

    var body: some View {
        Button { go(job.map { .result($0) } ?? .thread(line.id)) } label: {
            VStack(alignment: .leading, spacing: Space.tight) {
                Text(line.title).type(.sub, .semibold).foregroundStyle(line.id > 0 ? Tone.thread : Tone.muted).lineLimit(1)
                Text(text).foregroundStyle(Tone.text).lineLimit(4).multilineTextAlignment(.leading)
                HStack(spacing: Space.small) {
                    Text(isGood ? say("끝났어요") : say("끝내지 못했어요")).type(.sub).foregroundStyle(Tone.faint)
                    if files > 0 { Text(say("파일 \(files)개")).type(.sub).foregroundStyle(Tone.faint) }
                }
            }
            .padding(Space.card)
            .frame(maxWidth: .infinity, alignment: .leading)
            .plate()
            .contentShape(.bubble)
        }
        .buttonStyle(.plain)
        .accessibilityHint(say("결과를 열어요"))
    }
}
