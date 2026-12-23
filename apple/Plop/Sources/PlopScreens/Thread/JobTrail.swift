import PlopData
import PlopDesign
import PlopStore
import SwiftUI

/// 있는 그대로의 기록: 차례마다 쓴 도구와 그 출력, 고친 파일. 펼칠 때 가져온다.
struct JobTrail: View {
    let job: Int
    let plop: Plop
    let log: Show?
    @State private var isOpen = false
    @State private var trail: Trail?
    @State private var problem: String?
    @Environment(\.go) private var go

    var body: some View {
        VStack(alignment: .leading, spacing: 0) {
            SectionHead(say("기록"))
            VStack(alignment: .leading, spacing: 0) {
                Row(say("쓴 도구와 고친 파일"), sub: say("명령과 출력을 있는 그대로 봐요"), action: toggle) {
                    RowIcon(.steps)
                } tail: {
                    Glyph(.next, 11, .semibold).foregroundStyle(Tone.trace).rotationEffect(.degrees(isOpen ? 90 : 0))
                }
                if isOpen { rounds }
                Row(say("바뀐 것 보기"), opens: true, action: { go(.changes(job)) }) { RowIcon(.file) } tail: { EmptyView() }
                if let log { Row(log.name ?? say("작업 기록"), opens: true, action: { go(.show(log)) }) { RowIcon(.text) } tail: { EmptyView() } }
            }
            .padding(.vertical, 4)
            .plate()
        }
        .task(id: isOpen) { if isOpen { await load() } }
    }

    private func toggle() { withAnimation(Move.small) { isOpen.toggle() } }

    private func load() async {
        do throws(Fault) {
            trail = try await plop.trail(job: job)
            problem = nil
        } catch {
            if trail == nil { problem = error.line }
        }
    }

    @ViewBuilder private var rounds: some View {
        if let trail {
            if trail.rounds.isEmpty { Hint(say("아직 남은 기록이 없어요")).padding(Space.medium) }
            ForEach(trail.rounds) { round in RoundBlock(round: round, job: job, plop: plop) }
        } else if let problem {
            Hint(problem).padding(Space.medium)
        } else {
            SkeletonRows(2, tall: false).padding(.horizontal, Space.medium)
        }
    }
}

private struct RoundBlock: View {
    let round: Trail.Round
    let job: Int
    let plop: Plop

    var body: some View {
        VStack(alignment: .leading, spacing: 6) {
            HStack(spacing: 7) {
                if let worker = round.worker {
                    EngineDot(worker.ai.dot, side: 7)
                    Text(worker.line).type(.sub, .medium).foregroundStyle(Tone.text)
                }
                Spacer(minLength: Space.small)
                if let span { Text(span).type(.sub).foregroundStyle(Tone.faint) }
            }
            if let line = round.line { Text(line).type(.sub).foregroundStyle(Tone.muted) }
            ForEach(round.deeds) { deed in DeedLine(deed: deed, job: job, plop: plop) }
            ForEach(round.files, id: \.self) { path in
                HStack(spacing: 7) {
                    Glyph(.file, 11).foregroundStyle(Tone.faint)
                    Text((path as NSString).lastPathComponent).type(.sub).foregroundStyle(Tone.text).lineLimit(1)
                }
            }
        }
        .padding(.horizontal, Space.medium)
        .padding(.vertical, Space.small)
        .overlay(alignment: .top) { Hairline(from: Space.medium) }
    }

    private var span: String? {
        guard let from = round.from, let to = round.to else { return nil }
        return Moment.span(Int(to.timeIntervalSince(from)))
    }
}

/// 명령 하나. 누르면 출력이 펼쳐진다. 줄여서 온 것이면 온전한 글을 다시 받는다.
private struct DeedLine: View {
    let deed: Trail.Deed
    let job: Int
    let plop: Plop
    @State private var isOpen = false
    @State private var whole: String?

    var body: some View {
        VStack(alignment: .leading, spacing: 4) {
            Button { withAnimation(Move.small) { isOpen.toggle() } } label: {
                HStack(alignment: .firstTextBaseline, spacing: 7) {
                    Glyph(deed.hasFailed ? .close : .check, 9, .bold).foregroundStyle(deed.hasFailed ? Tone.strong : Tone.trace)
                    Text(deed.text).font(.system(size: 13, design: .monospaced)).foregroundStyle(Tone.text).lineLimit(isOpen ? nil : 1).multilineTextAlignment(.leading)
                    Spacer(minLength: 0)
                }
                .frame(minHeight: Extent.touch)
                .contentShape(Rectangle())
            }
            .buttonStyle(.plain)
            if isOpen, let out = whole ?? deed.out {
                ScrollView(.horizontal) {
                    Text(out).font(.system(size: 13, design: .monospaced)).foregroundStyle(Tone.muted).fixedSize().textSelection(.enabled).padding(10)
                }
                .background(Tone.fill, in: RoundedRectangle(cornerRadius: Round.small, style: .continuous))
                .task { if deed.isCut, whole == nil { whole = await plop.output(job: job, at: deed.id) } }
            }
        }
        .heldMenu { [[MenuItem(say("복사"), .copy) { BubbleHand.copy([deed.text, whole ?? deed.out].compactMap(\.self).joined(separator: "\n"), plop) }]] }
    }
}
