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
    init(_ chat: Chat, _ known: Bench?, isWaiting: Bool) {
        id = chat.id
        title = chat.title
        sub = chat.now ?? chat.line ?? known?.line
        project = chat.project ?? known?.project
        let steps = chat.steps.flatMap { $0.inner.isEmpty ? [$0] : $0.inner }
        ai = chat.worker ?? (steps.first { $0.state == .now } ?? steps.first)?.worker?.ai ?? known?.worker?.ai
        mark = isWaiting || known?.phase == .waiting ? .waiting : .running
        job = known?.job
    }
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
        self.init(running: plop.threads.running, asking: plop.work.turns, known: plop.threads.board.known, waiting: Set(waiting))
    }

    /// 물어보느라 멈춘 것은 오른쪽의 내 차례에 있다. 여섯을 넘으면 정말 하는 중인 것부터 놓는다.
    init(running: [Chat], asking: [Turn], known: [Int: Bench] = [:], waiting: Set<Int> = []) {
        let asking = Set(asking.compactMap(\.thread))
        var rows = running.filter { !asking.contains($0.id) }.map { chat in
            let row = known[chat.id]
            return HomeRow(chat, row, isWaiting: row?.job.map(waiting.contains) ?? false)
        }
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
            .overlay(alignment: .leading) { Capsule().fill(Tone.text).frame(width: max(4, 40 * part)) }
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
                Text(say("내 차례")).type(.row, .semibold)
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
        .buttonStyle(DimStyle())
        .seenThroughWater(count)
        .accessibilityElement()
        .accessibilityLabel(say("내 차례 \(count)개"))
        .accessibilityAddTraits(.isButton)
    }
}
