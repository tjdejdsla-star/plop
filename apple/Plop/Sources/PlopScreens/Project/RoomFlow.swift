import Foundation
import PlopData

/// 방의 대화를 화면의 차례로 묶은 것. 맡긴 말의 결과는 다음 말을 하기 전까지 그 카드 바로 아래에 붙는다.
/// 시작했다는 것과 단계는 줄을 세우지 않고 카드의 작은 글로만 보인다.
nonisolated struct RoomFlow: Equatable {
    struct Turn: Identifiable, Equatable {
        let item: Room
        var ends: [End] = []
        var id: String { item.id }
    }

    /// 스레드 하나의 끝.
    struct End: Identifiable, Equatable {
        let id: String
        let thread: Room.Line
        let job: Int?
        let text: String
        let isGood: Bool
        var rest = Room.End()

        /// 카드 바로 아래에 접어 둔 한 줄. 비면 끝났다는 말만 있다.
        var line: String { RoomFlow.brief(cut.first ?? "") }
        /// 그 밑의 작은 글: 나온 파일과 못 한 것.
        var small: String? {
            let bits = [rest.files, rest.isShort || cut.count > 1 ? say("못 한 것 1") : nil].compactMap(\.self)
            return bits.isEmpty ? nil : bits.joined(separator: " · ")
        }
        /// 따로 선 말풍선의 글.
        var whole: String { (isGood ? say("끝났어요") : say("멈췄어요")) + (text.isEmpty ? "" : "\n" + text) }
        /// 본체가 못 한 것을 글 끝에 이어 적기도 한다.
        private var cut: [String] { text.components(separatedBy: " · 못 한 것") }
    }

    private(set) var turns: [Turn] = []
    /// 이 방에서 맡긴 스레드들. 최근 것부터.
    private(set) var threads: [Room.Line] = []
    /// 아직 도는 스레드가 지금 하는 것.
    private(set) var now: [Int: String] = [:]
    /// 스레드마다 마지막에 온 결과.
    private(set) var last: [Int: End] = [:]

    init(_ items: [Room] = []) {
        var open: [Int: Int] = [:]
        for item in items {
            switch item {
            case .started(_, let line, _): now[line.id] = say("시작")
            case .step(_, let line, let text, let index, let count, _): now[line.id] = count > 0 ? "\(index)/\(count) \(text)" : text
            case .said:
                open = [:]
                turns.append(Turn(item: item))
            case .sent(_, let lines, _, _, _):
                for line in lines { open[line.id] = turns.count }
                threads = lines + threads.filter { old in !lines.contains { $0.id == old.id } }
                turns.append(Turn(item: item))
            case .done(let id, let line, let job, let text, let isGood, let rest, _):
                let end = End(id: id, thread: line, job: job, text: text, isGood: isGood, rest: rest)
                now[line.id] = nil
                last[line.id] = end
                if let place = open.removeValue(forKey: line.id) {
                    turns[place].ends.append(end)
                } else {
                    turns.append(Turn(item: item, ends: [end]))
                }
            case .ask, .reply: turns.append(Turn(item: item))
            }
        }
    }

    /// 맡긴 카드의 작은 글: 하는 중이면 지금 하는 것, 끝났으면 걸린 시간이나 멈췄다는 말. `job` 은 그 카드로 맡긴 일.
    func note(_ thread: Int, _ phase: Bench.Phase, job: Int?) -> String? {
        if phase == .working, let now = now[thread] { return now }
        guard phase == .fresh || phase == .done, let end = last[thread], job == nil || end.job == job else { return nil }
        return end.isGood ? end.rest.time : say("중단")
    }

    /// 접어 둔 결과의 한 줄. 60자 안에서 끝나는 문장까지 보이고, 첫 문장이 그보다 길면 그 문장을 다 보인다.
    static func brief(_ text: String) -> String {
        let line = text.split(separator: "\n").first.map { $0.trimmingCharacters(in: .whitespaces) } ?? ""
        guard line.count > most else { return line }
        let ends = line.indices.filter { i in
            let next = line.index(after: i)
            return ".?!。".contains(line[i]) && (next == line.endIndex || line[next].isWhitespace)
        }
        let within = ends.last { (20..<most).contains(line.distance(from: line.startIndex, to: $0)) }
        if let end = within ?? ends.first(where: { line.distance(from: line.startIndex, to: $0) < most * 2 }) { return String(line[...end]) }
        return line.prefix(most - 2).trimmingCharacters(in: .whitespaces) + "…"
    }

    private static let most = 60
}
