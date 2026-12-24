import PlopData
import PlopDesign
import PlopStore
import SwiftUI

/// 맨 아래의 "기록" 한 줄. 펼치면 하는 동안 남긴 말, 맡긴 말, 왜 이 AI 인지, 쓴 것, 쓴 도구와 고친 파일이 나온다.
struct JobTrail: View {
    let page: JobPage
    let plop: Plop
    @State private var isOpen = false
    @Environment(\.unfold) private var unfold

    var body: some View {
        let notes = JobNotes(page)
        VStack(alignment: .leading, spacing: 0) {
            Button { unfold { isOpen.toggle() } } label: {
                HStack(spacing: 6) {
                    Text(say("기록")).type(.sub, .semibold).foregroundStyle(Tone.faint)
                    if let notes { Text(verbatim: "\(notes.count)").type(.aside).monospacedDigit().foregroundStyle(Tone.faint) }
                    Glyph(.down, 11, .semibold).foregroundStyle(Tone.trace).rotationEffect(.degrees(isOpen ? 180 : 0))
                    Spacer(minLength: 0)
                }
                .frame(minHeight: Extent.touch)
                .contentShape(Rectangle())
            }
            .buttonStyle(.plain)
            .feel(isOpen)
            .accessibilityValue(isOpen ? say("펼침") : say("접힘"))
            if isOpen {
                VStack(alignment: .leading, spacing: 18) {
                    notes
                    JobRecord(page: page, plop: plop)
                }
                .padding(.bottom, 8)
                .transition(.opacity)
            }
        }
        .padding(.top, 10)
        .overlay(alignment: .top) { Hairline() }
    }
}

private struct JobRecord: View {
    let page: JobPage
    let plop: Plop
    @State private var trail: Trail?
    @State private var problem: String?
    @Environment(\.go) private var go

    var body: some View {
        VStack(alignment: .leading, spacing: 18) {
            if let asked = page.asked { part(say("맡긴 말")) { Text(asked).type(.plain).foregroundStyle(Tone.muted).textSelection(.enabled) } }
            if let why = page.job.pick?.why { Text(why).type(.sub).foregroundStyle(Tone.faint) }
            if let used { part(say("쓴 것")) { used } }
            part(say("쓴 도구와 고친 파일")) { rounds }
            VStack(alignment: .leading, spacing: 0) {
                door(say("바뀐 것 보기")) { go(.changes(page.job.id)) }
                if let log = page.process?.log { door(say("작업 기록 전체 보기")) { go(.show(log)) } }
            }
        }
        .fixedSize(horizontal: false, vertical: true)
        .frame(maxWidth: .infinity, alignment: .leading)
        .task { await load() }
    }

    private func part<Inside: View>(_ head: String, @ViewBuilder inside: () -> Inside) -> some View {
        VStack(alignment: .leading, spacing: Space.small) {
            Text(head).type(.sub, .semibold).foregroundStyle(Tone.faint)
            inside()
        }
        .frame(maxWidth: .infinity, alignment: .leading)
    }

    private func door(_ words: String, _ open: @escaping () -> Void) -> some View {
        Button(action: open) {
            HStack(spacing: 4) {
                Text(words).type(.sub, .medium)
                Glyph(.next, 10, .semibold)
            }
            .foregroundStyle(Tone.muted)
            .frame(minHeight: 36)
            .contentShape(Rectangle())
        }
        .buttonStyle(DimStyle())
    }

    /// 걸린 시간과 쓴 양, 함께한 AI. 끝난 일에만 있다.
    private var used: ProcessFace? {
        guard var process = page.process else { return nil }
        process.phases = []
        process.changes = []
        process.log = nil
        return process.seconds == nil && process.tokens == nil && process.who.isEmpty && process.basis.isEmpty ? nil : ProcessFace(process: process)
    }

    private func load() async {
        do throws(Fault) {
            trail = try await plop.trail(job: page.job.id)
            problem = nil
        } catch {
            if trail == nil { problem = error.line }
        }
    }

    @ViewBuilder private var rounds: some View {
        if let trail {
            if trail.rounds.isEmpty { Text(say("아직 남은 기록이 없어요")).type(.sub).foregroundStyle(Tone.faint) }
            ForEach(trail.rounds) { round in RoundBlock(round: round, job: page.job.id, plop: plop) }
        } else if let problem {
            Hint(problem)
        } else {
            Skeleton(width: 180)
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
                    EngineDot(worker.ai.dot, side: 6)
                    Text(worker.whole).type(.sub, .medium).foregroundStyle(Tone.text)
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
        .padding(.bottom, Space.small)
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
    @Environment(\.unfold) private var unfold
    @State private var whole: String?

    var body: some View {
        VStack(alignment: .leading, spacing: 4) {
            Button { unfold { isOpen.toggle() } } label: {
                HStack(alignment: .firstTextBaseline, spacing: 7) {
                    Glyph(deed.hasFailed ? .close : .check, 9, .bold).foregroundStyle(deed.hasFailed ? Tone.strong : Tone.trace)
                    Text(deed.text).font(.system(size: 13, design: .monospaced)).foregroundStyle(Tone.text).lineLimit(isOpen ? nil : 1).multilineTextAlignment(.leading)
                    Spacer(minLength: 0)
                }
                .frame(minHeight: pick(28, 36))
                .contentShape(Rectangle())
            }
            .buttonStyle(.plain)
            .feel(isOpen)
            if isOpen, let out = whole ?? deed.out {
                ScrollView(.horizontal) {
                    Text(out).font(.system(size: 13, design: .monospaced)).foregroundStyle(Tone.muted).fixedSize().textSelection(.enabled).padding(10)
                }
                .background(Tone.well, in: RoundedRectangle(cornerRadius: Round.small, style: .continuous))
                .task { if deed.isCut, whole == nil { whole = await plop.output(job: job, at: deed.id) } }
            }
        }
        .heldMenu { [[MenuItem(say("복사"), .copy) { BubbleHand.copy([deed.text, whole ?? deed.out].compactMap(\.self).joined(separator: "\n"), plop) }]] }
    }
}
