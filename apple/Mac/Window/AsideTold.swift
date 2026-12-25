import PlopData
import PlopDesign
import PlopScreens
import PlopStore
import PlopText
import SwiftUI

/// "세부 정보": 그 결과가 바꾼 파일, 걸음, 맡은 AI, 같은 프로젝트의 다른 스레드. 넓으면 결과 옆에, 좁으면 작은 창에 뜬다.
struct AsideTold: View {
    enum Press { case changes, row(Bench), job(Int) }

    let plop: Plop
    let thread: Int?
    let job: Int?
    let files: [Patch.File]
    /// 프로젝트의 대화를 보는 중이면 그 이름.
    var room: String?
    let press: (Press) -> Void

    private var page: JobPage? { job.flatMap { plop.work.page(job: $0).value } }
    /// 옆에 붙여 둘 만한 것이 있나.
    var isWorth: Bool {
        if !files.isEmpty || page?.job.steps.isEmpty == false || page?.runs.isEmpty == false { return true }
        return room.map { (plop.threads.board.rooms[$0] ?? []).count > 1 } ?? false
    }

    /// 작은 창의 높이.
    var height: CGFloat { min(600, max(310, CGFloat(files.count + (page?.job.steps.count ?? 0) + (page?.runs.count ?? 0)) * 34 + 124)) }

    var body: some View {
        ScrollView {
            VStack(alignment: .leading, spacing: 0) {
                if !files.isEmpty { changed }
                if let steps = page?.job.steps, !steps.isEmpty { walk(steps) }
                if let runs = page?.runs, !runs.isEmpty { hands(runs) }
                if let basis = page?.job.basis {
                    BasisLines(basis, isSmall: true).padding(.top, 15)
                    rule
                }
                near
                if let job {
                    Button { press(.job(job)) } label: {
                        HStack(spacing: 7) {
                            Glyph(.detail, 12)
                            Text(say("작업 세부 내용"))
                        }
                        .padding(.vertical, 13)
                        .contentShape(Rectangle())
                    }
                    .buttonStyle(DeskStyle(ink: Tone.text))
                }
            }
            .type(12)
            .foregroundStyle(Tone.text)
            .frame(maxWidth: .infinity, alignment: .leading)
            .padding(.horizontal, 16)
            .padding(.bottom, 25)
        }
        .background(Tone.side)
        .overlay(alignment: .leading) { Tone.line.frame(width: 1) }
    }

    @ViewBuilder private var changed: some View {
        head(say("변경 파일  \(files.count)"))
        ForEach(files) { file in
            Button { press(.changes) } label: {
                HStack(spacing: 6) {
                    Glyph(.file, 11)
                    Text(file.name).lineLimit(1).truncationMode(.middle)
                    Spacer(minLength: 2)
                    Text("+\(file.added)").monospacedDigit()
                    Text("−\(file.removed)").monospacedDigit().foregroundStyle(Tone.faint)
                }
                .type(11.5)
                .foregroundStyle(Tone.muted)
                .padding(.horizontal, 2)
                .frame(height: 33)
                .contentShape(Rectangle())
            }
            .buttonStyle(DeskStyle(ink: Tone.muted))
            .help(file.path)
        }
        rule
    }

    @ViewBuilder private func walk(_ steps: [Step]) -> some View {
        head(say("작업 단계"))
        ForEach(Array(steps.enumerated()), id: \.offset) { _, step in
            HStack(spacing: 7) {
                mark(step).frame(width: 16)
                Text(step.title).foregroundStyle(Tone.muted).lineLimit(2)
            }
            .frame(minHeight: 30)
        }
        rule
    }

    @ViewBuilder private func hands(_ runs: [JobPage.Run]) -> some View {
        head(say("에이전트"))
        ForEach(runs, id: \.ai) { run in
            HStack(spacing: 7) {
                ThreadDot(ai: run.ai)
                Text(run.ai.name).lineLimit(1)
                Spacer(minLength: 0)
                switch run.end {
                case nil: PlopDesign.Mark.running
                case true?: Text(say("완료")).foregroundStyle(Tone.faint)
                case false?: Text(say("확인 필요")).foregroundStyle(Tone.faint)
                }
            }
            .frame(height: 32)
            .accessibilityElement(children: .combine)
        }
        rule
    }

    @ViewBuilder private var near: some View {
        let home = room ?? plop.threads.bench.value?.first { $0.id == thread }?.project
        let rows = (home.flatMap { plop.threads.board.rooms[$0] } ?? []).filter { $0.job != nil && $0.job != job }.prefix(8)
        if !rows.isEmpty {
            head(say("같은 프로젝트의 스레드"))
            ForEach(rows) { row in
                Button { press(.row(row)) } label: {
                    HStack(spacing: 7) {
                        ThreadDot(ai: row.worker?.ai)
                        Text(row.title).lineLimit(1)
                        Spacer(minLength: 0)
                        row.phase.treeMark
                    }
                    .frame(height: 33)
                    .contentShape(Rectangle())
                }
                .buttonStyle(DeskStyle(ink: Tone.text))
            }
        }
    }

    private func head(_ words: String) -> some View { Text(words).type(12.5, .semibold).padding(.top, 18).padding(.bottom, 10) }

    private var rule: some View { Tone.line.frame(height: 1).padding(.top, 15) }

    @ViewBuilder private func mark(_ step: Step) -> some View {
        switch step.state {
        case .done: Glyph(.done, 12).foregroundStyle(Tone.faint)
        case .now: PlopDesign.Mark.running
        default: Circle().strokeBorder(Tone.faint, lineWidth: 1).frame(width: 13, height: 13)
        }
    }
}

/// "세부 정보"를 어디에 두었나.
struct Telling {
    /// 넓은 칸에서 결과 옆에 붙여 둔다.
    var isBeside: Bool
    /// 작은 창으로 띄웠다.
    var isOpen = false
    /// 그 결과가 바꾼 파일.
    var files: [Patch.File] = []

    /// 옆에 붙여 둘 만큼 넓고, 결과를 보는 중이다.
    static func fits(_ width: CGFloat, _ part: Aside.Part?) -> Bool { width >= 630 && part == .preview }
}

struct TellButton: View {
    @Binding var telling: Telling
    let fits: Bool
    let isShown: Bool
    @Environment(\.accessibilityReduceMotion) private var isStill

    var body: some View {
        DeskButton(.info, say("세부 정보"), chosen: isShown, size: 13) {
            if fits { withAnimation(isStill ? nil : .easeOut(duration: 0.18)) { telling.isBeside.toggle() } } else { telling.isOpen = true }
        }
    }
}

extension View {
    /// 오른쪽에 붙인다.
    func beside(_ told: AsideTold, _ isShown: Bool, width: CGFloat) -> some View {
        HStack(spacing: 0) {
            frame(maxWidth: .infinity, maxHeight: .infinity)
            if isShown { told.frame(width: min(256, max(194, width * 0.285))) }
        }
    }

    /// 작은 창을 띄우고, 그 결과가 바꾼 파일을 읽어 둔다.
    func tells(_ told: AsideTold, _ telling: Binding<Telling>) -> some View { modifier(Tells(told: told, telling: telling)) }
}

private struct Tells: ViewModifier {
    let told: AsideTold
    @Binding var telling: Telling
    @Environment(Plop.self) private var plop

    func body(content: Content) -> some View {
        let job = told.job, changes = job.flatMap { plop.work.changes(job: $0).value }
        content
            .popover(isPresented: $telling.isOpen, arrowEdge: .trailing) { told.frame(width: 240, height: told.height) }
            .task(id: job) { if let job { await plop.work.page(job: job).watch() } }
            .task(id: job) {
                telling.files = []
                if let job { await plop.work.changes(job: job).watch() }
            }
            .task(id: changes) { if let changes { telling.files = await Patch.read(changes).files } }
    }
}
