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
        let line: Room.Line
        let job: Int?
        let text: String
        let isGood: Bool
        let files: Int
    }

    private(set) var turns: [Turn] = []
    /// 이 방에서 맡긴 스레드들. 최근 것부터.
    private(set) var threads: [Room.Line] = []
    /// 아직 도는 스레드가 지금 하는 것.
    private(set) var now: [Int: String] = [:]
    /// 끝까지 못 가고 멈춘 스레드.
    private(set) var stopped: Set<Int> = []

    init(_ items: [Room] = []) {
        var open: [Int: Int] = [:]
        for item in items {
            switch item {
            case .started(_, let line, _): now[line.id] = say("시작")
            case .step(_, let line, let text, let index, let count, _): now[line.id] = count > 1 ? "\(index)/\(count) \(text)" : text
            case .said:
                open = [:]
                turns.append(Turn(item: item))
            case .sent(_, let lines, _):
                for line in lines { open[line.id] = turns.count }
                threads = lines + threads.filter { old in !lines.contains { $0.id == old.id } }
                turns.append(Turn(item: item))
            case .done(let id, let line, let job, let text, let isGood, let files, _):
                now[line.id] = nil
                if isGood { stopped.remove(line.id) } else { stopped.insert(line.id) }
                let end = End(id: id, line: line, job: job, text: text, isGood: isGood, files: files)
                if let place = open.removeValue(forKey: line.id) {
                    turns[place].ends.append(end)
                } else {
                    turns.append(Turn(item: item, ends: [end]))
                }
            case .ask, .reply: turns.append(Turn(item: item))
            }
        }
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
