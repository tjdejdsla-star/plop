import PlopData
import PlopDesign
import PlopStore
import SwiftUI

/// 답 아래의 한 줄: 답한 AI 의 점, 어디까지 왔는지, 이어진 스레드와 답이 낳은 것으로 가는 길.
struct RecordTail: View {
    let talk: Talk
    let isLast: Bool

    var body: some View {
        if leads || talk.place != nil || !talk.links.isEmpty {
            HStack(spacing: 5) {
                if let worker = talk.worker { EngineDot(worker.ai.dot, side: 6) }
                if let word { Text(word).foregroundStyle(talk.hasFailed ? Tone.muted : Tone.faint) }
                TalkRoads(talk: talk, place: talk.isDone ? talk.place : nil, leads: leads)
            }
            .type(.tag, .regular)
            .padding(.leading, 6)
            .animation(Move.small, value: word)
        }
    }

    private var leads: Bool { talk.worker != nil || word != nil }

    private var word: String? {
        if !talk.isDone { return say("확인 중") }
        if talk.hasFailed { return say("도중에 멈춤") }
        return isLast ? say("답변 끝") : nil
    }
}

/// 답에 이어진 것으로 가는 길들: 스레드, 메모, 만들 기능, 링크.
struct TalkRoads: View {
    let talk: Talk
    let place: Talk.Place?
    /// 앞에 무엇이 있으면 가운뎃점으로 잇는다.
    let leads: Bool
    @Environment(\.go) private var go

    var body: some View {
        if let place { RecordLink(words: place.title, leads: leads) { go(.thread(place.id)) } }
        ForEach(talk.links.indices, id: \.self) { i in link(talk.links[i], leads: leads || place != nil || i > 0) }
    }

    @ViewBuilder private func link(_ link: Talk.Link, leads: Bool) -> some View {
        switch link {
        case .memo(let id): RecordLink(words: say("메모 보기"), leads: leads) { go(.memo(id)) }
        case .thread(let id, let title): RecordLink(words: title ?? say("스레드 보기"), leads: leads) { go(.thread(id)) }
        case .addon(let plan): RecordLink(words: say("만들 기능의 계획 보기"), leads: leads) { go(.plan(String(plan))) }
        case .web(let url): Link(destination: url) { RecordLinkWords(words: url.host() ?? say("링크 열기"), leads: leads) }
        case .jobs(let jobs):
            if place == nil, let job = jobs.first { RecordLink(words: say("맡긴 일 보기"), leads: leads) { go(.job(job)) } }
        }
    }
}

private struct RecordLink: View {
    let words: String
    let leads: Bool
    let action: () -> Void

    var body: some View {
        Button(action: action) { RecordLinkWords(words: words, leads: leads) }.buttonStyle(DimStyle())
    }
}

private struct RecordLinkWords: View {
    let words: String
    let leads: Bool

    var body: some View {
        HStack(spacing: 4) {
            if leads { Text("·").foregroundStyle(Tone.faint).accessibilityHidden(true) }
            Text(words).lineLimit(1)
            Glyph(.next, 8.5, .semibold).opacity(0.7)
        }
        .type(.sub)
        .foregroundStyle(Tone.muted)
        .padding(.vertical, 12)
        .contentShape(Rectangle())
        // 보이는 줄은 그대로 두고 눌리는 자리만 넓힌다
        .padding(.vertical, -12)
    }
}

/// 말이 그대로 일이 된 자리. 그 일이 끝나면 화살표가 체크로 바뀐다.
struct RecordHanded: View {
    let talk: Talk
    let plop: Plop
    @Environment(\.go) private var go

    private enum State { case going, done, stopped }

    var body: some View {
        let state = state
        Button(action: open) {
            HStack(spacing: 12) {
                Glyph(state == .done ? .check : state == .stopped ? .rest : .hand, 12, .semibold)
                    .foregroundStyle(state == .done ? Tone.inverse : Tone.muted)
                    .frame(width: 30, height: 30)
                    .background(state == .done ? Tone.strong : Tone.fill, in: .circle)
                VStack(alignment: .leading, spacing: 2) {
                    Text(talk.text).type(.value, .medium).foregroundStyle(Tone.strong)
                    Text(words(state)).type(.sub).foregroundStyle(Tone.faint)
                }
                .lineLimit(1)
                Spacer(minLength: 6)
                Glyph(.next, 12, .semibold).foregroundStyle(Tone.trace)
            }
            .padding(.trailing, 4)
            .padding(.vertical, 6)
            .contentShape(Rectangle())
        }
        .buttonStyle(DimStyle())
        .accessibilityElement(children: .combine)
        .accessibilityHint(talk.place == nil ? say("일을 열어요") : say("스레드를 열어요"))
        .animation(Move.small, value: state)
    }

    private func words(_ state: State) -> String {
        switch state {
        case .going: say("일로 맡겼어요")
        case .done: say("끝났어요")
        case .stopped: say("잠깐 멈춤")
        }
    }

    private var job: Int? {
        for case .jobs(let jobs) in talk.links { return jobs.first }
        return nil
    }

    private var state: State {
        guard let job else { return .going }
        switch plop.work.jobs.first(where: { $0.id == job })?.phase {
        case .failed, .canceled: return .stopped
        case .done: return .done
        case .none: return plop.work.outcome(of: job) == nil ? .going : .done
        default: return .going
        }
    }

    private func open() {
        if let place = talk.place { go(.thread(place.id)) } else if let job { go(.job(job)) }
    }
}

/// 말이 간 스레드와 그 스레드의 지금.
struct RecordCard: View {
    let talk: Talk
    /// 도는 중이거나 내 차례면 지금 모습.
    let chat: Chat?
    @Environment(\.go) private var go

    var body: some View {
        if let place = talk.place {
            Button { go(.thread(place.id)) } label: {
                HStack(spacing: 12) {
                    if let worker = chat?.worker { EngineDot(worker.dot) }
                    VStack(alignment: .leading, spacing: 3) {
                        Text([chat?.project ?? place.project, chat?.title ?? place.title].compactMap(\.self).joined(separator: " › "))
                            .tracking(-0.2)
                            .type(.value, .medium)
                            .foregroundStyle(Tone.strong)
                            .lineLimit(1)
                        if let now = now(place) { Text(now).type(.sub).foregroundStyle(Tone.faint).lineLimit(2).contentTransition(.opacity) }
                    }
                    Spacer(minLength: 4)
                    RecordSign(mark: chat?.mark ?? place.mark)
                    Glyph(.next, 12, .semibold).foregroundStyle(Tone.trace)
                }
                .padding(.horizontal, 14)
                .padding(.vertical, 12)
                .overlay { RoundedRectangle(cornerRadius: 18, style: .continuous).strokeBorder(Tone.line, lineWidth: 1) }
                .contentShape(RoundedRectangle(cornerRadius: 18, style: .continuous))
            }
            .buttonStyle(DimStyle())
            .accessibilityElement(children: .combine)
            .accessibilityHint(say("스레드를 열어요"))
        }
    }

    private func now(_ place: Talk.Place) -> String? {
        switch chat?.mark ?? place.mark {
        case .working:
            let now = chat?.now ?? place.now
            guard let steps = place.steps, steps > 0, let step = place.step else { return now }
            return ["\(min(max(step, 1), steps))/\(steps)", now].compactMap(\.self).joined(separator: " ")
        case .mine: return chat?.need?.text ?? place.now
        case .fresh, .rest: return place.result ?? chat?.line
        }
    }
}

/// 하던 이야기에 이어 붙인 말.
struct RecordJoined: View {
    let talk: Talk
    @Environment(\.go) private var go

    var body: some View {
        if let place = talk.place {
            Button { go(.thread(place.id)) } label: {
                HStack(spacing: 6) {
                    Glyph(.move, 11, .semibold)
                    Text(say("\(place.title)에 이었어요")).type(.sub).lineLimit(1)
                }
                .foregroundStyle(Tone.faint)
                .padding(.leading, 6)
                .frame(minHeight: Extent.touch)
                .contentShape(Rectangle())
            }
            .buttonStyle(DimStyle())
            .accessibilityHint(say("스레드를 열어요"))
        }
    }
}

/// 스레드가 내 차례가 되거나 새 결과가 나온 때 남는 한 줄.
struct RecordNews: View {
    let talk: Talk
    let chat: Chat?
    @Environment(\.go) private var go

    var body: some View {
        if let place = talk.place {
            Button { go(.thread(place.id)) } label: {
                HStack(spacing: 8) {
                    Text("\(Text(place.title).foregroundStyle(Tone.strong))\(Text(talk.text.isEmpty ? "" : " · \(talk.text)").foregroundStyle(Tone.faint))")
                        .type(.sub, tight: true)
                        .multilineTextAlignment(.leading)
                        .lineLimit(2)
                    Spacer(minLength: 0)
                    RecordSign(mark: chat?.mark ?? place.mark)
                }
                .padding(.horizontal, 6)
                .frame(minHeight: Extent.touch)
                .contentShape(Rectangle())
            }
            .buttonStyle(DimStyle())
            .accessibilityElement(children: .combine)
            .accessibilityHint(say("스레드를 열어요"))
        }
    }
}

/// 줄 끝의 표시. 다 본 것은 비운다.
private struct RecordSign: View {
    let mark: PlopData.Mark

    var body: some View {
        if mark != .rest { mark.sign }
    }
}
