import PlopData
import PlopDesign
import PlopStore
import PlopWater
import SwiftUI

/// Mac 첫 화면의 줄 하나: 하는 중이거나 차례를 기다리는 스레드.
struct HomeRow: Identifiable, Hashable {
    /// 물방울에서 나온 방울이 이 번호의 줄에 가서 앉는다.
    let id: Int
    let title: String
    let sub: String?
    let project: String?
    let ai: AI?
    let mark: PlopDesign.Mark
    let job: Int?

    /// known 은 작업실의 줄. 소식에는 없는 것을 여기서 채운다.
    init(_ chat: Chat, _ known: Bench?, waiting: Set<Int>) {
        id = chat.id
        title = chat.title
        sub = known?.line ?? chat.now ?? chat.line
        project = chat.project ?? known?.project
        let step = chat.steps.going
        ai = known?.worker?.ai ?? chat.worker ?? (step?.inner.going ?? step)?.worker?.ai
        job = known?.job ?? step?.job
        mark = job.map(waiting.contains) == true || known?.phase == .waiting || known?.isQueued == true ? .waiting : .running
    }
}

private extension [Step] {
    /// 지금 하는 걸음. 아직 시작하지 않았으면 첫 걸음.
    var going: Step? { first { $0.state == .now } ?? first }
}

/// Mac 첫 화면에 놓을 줄들.
struct HomeRows: Equatable {
    private(set) var shown: [HomeRow] = []
    /// 자리가 없어 여기에 놓지 못한 것.
    private(set) var more = 0
    /// 작은 방울이 앉을 줄.
    var going: [Int] { shown.map(\.id) }

    static let most = 6

    init(_ plop: Plop) {
        let waiting = plop.work.jobs.compactMap { job in if case .waiting = job.phase { job.id } else { nil } }
        self.init(running: plop.threads.running, asking: plop.work.turns, known: plop.threads.board.known, waiting: Set(waiting), order: plop.work.jobs.map(\.id))
    }

    /// 물어보느라 멈춘 것은 오른쪽의 내 차례에 있다. 맡긴 차례(order)대로 놓고, 여섯을 넘으면 정말 하는 중인 것부터.
    init(running: [Chat], asking: [Turn], known: [Int: Bench] = [:], waiting: Set<Int> = [], order: [Int] = []) {
        let asking = Set(asking.compactMap(\.thread))
        let place = Dictionary(order.enumerated().map { ($1, $0) }, uniquingKeysWith: min)
        var rows = running.filter { !asking.contains($0.id) }.map { HomeRow($0, known[$0.id], waiting: waiting) }.enumerated()
            .map { (row: $1, at: ($1.job.flatMap { place[$0] } ?? order.count, $0)) }.sorted { $0.at < $1.at }.map(\.row)
        if rows.count > Self.most { rows = rows.filter { $0.mark == .running } + rows.filter { $0.mark != .running } }
        shown = Array(rows.prefix(Self.most))
        more = rows.count - shown.count
    }
}

/// 얼마나 했는지. 짧은 한 줄.
struct HomePart: View {
    let part: Double

    var body: some View {
        Capsule().fill(Tone.line)
            .overlay(alignment: .leading) { Capsule().fill(Tone.muted).frame(width: max(4, 40 * part)) }
            .frame(width: 40, height: 3)
            .animation(Move.small, value: part)
            .accessibilityElement()
            .accessibilityLabel(say("진행"))
            .accessibilityValue(Text(part, format: .percent.precision(.fractionLength(0))))
    }
}

/// 내 차례가 있을 때의 개나리색 알약.
struct HomePill: View {
    let count: Int
    let press: () -> Void

    var body: some View {
        Button(action: press) {
            HStack(spacing: 10) {
                Text(say("내 차례")).type(.value, .semibold)
                Text("\(count)")
                    .type(.tag, .semibold)
                    .monospacedDigit()
                    .foregroundStyle(Tone.turnFill)
                    .padding(.horizontal, 7)
                    .frame(minWidth: 22, minHeight: 22)
                    .background(Tone.turnInk, in: Capsule())
                    .contentTransition(.numericText(value: Double(count)))
                Glyph(.next, 13, .semibold).opacity(0.65)
            }
            .foregroundStyle(Tone.turnInk)
            .padding(.leading, 20)
            .padding(.trailing, 12)
            .frame(minHeight: 48)
            .background(Tone.turnFill, in: .bubble)
            .contentShape(.bubble)
        }
        .buttonStyle(PressStyle())
        .seenThroughWater(count)
        .accessibilityElement()
        .accessibilityLabel(say("내 차례 \(count)개"))
        .accessibilityAddTraits(.isButton)
    }
}
