import PlopData
import PlopDesign
import PlopStore
import PlopText
import SwiftUI

/// AI 가 일하며 남긴 기록. 돌린 명령과 만진 파일, 결과만 먼저 보이고 오간 말까지 모두는 펼쳐서 본다.
struct JobTape: View {
    let job: Int
    @State private var traces: [Trace] = []
    @State private var raw = PlopText.Output()
    @State private var showsAll = false
    @State private var isRead = false
    @State private var isOpening = false
    @Environment(Plop.self) private var plop
    @Environment(\.go) private var go

    var body: some View {
        Leaf(say("작업 기록"), .side, width: .infinity) {
            if traces.isEmpty, isRead {
                Blank(say("남은 기록이 없어요"), .text, sub: say("기록은 일이 끝나고 이레 동안 남아요"))
            } else if traces.isEmpty {
                SkeletonRows().padding(Space.side)
            } else if showsAll {
                Log(raw)
            } else {
                Column(width: .infinity, gap: Space.tight) {
                    ForEach(shown) { line($0) }
                    if !shown.contains(where: { $0.kind != .start }) { Text(say("아직 돌린 명령이 없어요")).type(.sub).foregroundStyle(Tone.muted) }
                }
                .defaultScrollAnchor(.bottom)
                .defaultScrollAnchor(.top, for: .alignment)
            }
        } tail: {
            if !traces.isEmpty { BarButton(.steps, showsAll ? say("간추려 보기") : say("오간 말까지 모두 보기")) { showsAll.toggle() } }
        }
        .bottomBar {
            GlassButton(say("터미널에서 이어 하기"), .web, .main) { resume() }.disabled(isOpening).padding(.vertical, Space.medium)
        }
        .task(id: job) {
            var rest = ""
            for await piece in plop.files.output(of: job) {
                raw.add(piece.data)
                let lines = (rest + piece.data).split(separator: "\n", omittingEmptySubsequences: false)
                rest = lines.last.map(String.init) ?? ""
                for line in lines.dropLast() { if let trace = Trace(String(line), traces.count) { traces.append(trace) } }
                isRead = true
            }
            isRead = true
        }
    }

    private var shown: [Trace] { traces.filter { $0.kind != .said } }

    private func line(_ trace: Trace) -> some View {
        HStack(alignment: .firstTextBaseline, spacing: Space.small) {
            Text(trace.kind == .command ? "$" : trace.kind == .end ? "→" : "·").foregroundStyle(Tone.faint).accessibilityHidden(true)
            Text(verbatim: trace.kind == .start ? say("\(trace.words)에 맡김") : trace.words).foregroundStyle(trace.kind == .tool || trace.kind == .start ? Tone.muted : Tone.strong)
                .textSelection(.enabled)
                .frame(maxWidth: .infinity, alignment: .leading)
        }
        .font(.system(size: 12.5, design: trace.kind == .end || trace.kind == .start ? .default : .monospaced))
        .padding(.top, trace.kind == .end || trace.kind == .start ? Space.small : 0)
    }

    private func resume() {
        isOpening = true
        Task {
            if let name = await plop.terminal(job: job) { go(.terminal(name)) }
            isOpening = false
        }
    }
}
