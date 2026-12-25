import PlopData
import PlopDesign
import PlopScreens
import PlopStore
import SwiftUI

/// 만든 것 하나를 크게: 작업실의 살펴보기와 같은 갈래에, 그 대화로 이어 가는 단추가 있다.
struct MadePane: View {
    struct Made {
        let job: Int?
        let show: Show?

        /// 결과나 파일이 아니면 nil.
        init?(_ place: Place, _ plop: Plop) {
            switch place {
            case .result(let job): (self.job, show) = (job, plop.work.outcome(of: job)?.lead)
            case .show(let show): (job, self.show) = (show.job, show)
            default: return nil
            }
        }
    }

    let studio: Studio
    let made: Made
    let width: CGFloat
    @State private var part = Aside.Part.preview
    /// 그 위에 연 것들.
    @State private var stack: [Place] = []
    /// 다시 불러오려고 새로 짓는 번호.
    @State private var round = 0
    @State private var telling = Telling(isBeside: false)
    @Environment(Plop.self) private var plop

    var body: some View {
        let told = AsideTold(plop: plop, thread: thread, job: made.job, files: telling.files, press: press), fits = Telling.fits(width, stack.isEmpty ? part : nil)
        let isBeside = telling.isBeside && fits && told.isWorth
        VStack(spacing: 0) {
            AsideTabs(part: stack.isEmpty ? part : nil, job: made.job, width: width) { (part, stack) = ($0, []) } tail: {
                TellButton(telling: $telling, fits: fits, isShown: isBeside)
            }
            if let top = stack.last {
                PlaceView(top).id(top).environment(\.leave, Leave { stack.removeLast() })
            } else {
                name
                AsidePart(part: part, thread: thread, seen: Seen(job: made.job, show: made.show), terminal: nil)
                    .id("\(part.rawValue)/\(round)")
                    .environment(\.leave, nil)
                    .environment(\.leafFoot, foot)
                    .beside(told, isBeside, width: width)
            }
        }
        .environment(\.jot, Jot { studio.jot($0, about: $1, plop) })
        .environment(\.go, Go { if $0.isBeside { stack.append($0) } else { studio.go($0) } })
        .tells(told, $telling)
    }

    private func press(_ press: AsideTold.Press) {
        telling.isOpen = false
        switch press {
        case .changes: part = .changes
        case .row(let row): if let job = row.job { stack.append(.result(job)) }
        case .job(let job): stack.append(.job(job))
        }
    }

    private var thread: Int? { made.job.flatMap { plop.work.page(job: $0).value?.thread } }

    private var name: some View {
        HStack(spacing: 6) {
            Text(made.show?.name ?? made.job.flatMap { plop.work.outcome(of: $0)?.title } ?? "").type(13, .medium).foregroundStyle(Tone.text)
                .lineLimit(1).truncationMode(.middle).padding(.horizontal, 5)
            Spacer(minLength: 0)
            DeskButton(.retry, say("다시 불러오기"), size: 12, side: 25) {
                round += 1
                if part == .files, let thread { plop.files.walk(in: "thread:\(thread)").reload() }
            }
            DeskPill(say("이어서 부탁하기")) {
                // 스레드가 없는 결과에는 그 자리에서 답장한다
                guard let thread else { return stack = made.job.map { [.result($0)] } ?? [] }
                plop.pens[.thread(thread)].isTyping = true
                studio.go(.thread(thread))
            }
            .disabled(made.job == nil)
            .padding(.leading, 4)
        }
        .padding(.horizontal, 12)
        .deskHead(40)
        .background(Tone.side)
    }

    /// 미리보기와 변경에만 아래 줄이 있다.
    private var foot: LeafFoot? {
        guard let job = made.job, part == .preview || part == .changes else { return nil }
        return LeafFoot(say("작업 #\(job)"), say("작업 세부 내용 열기")) { stack.append(.job(job)) }
    }
}
