import PlopData
import PlopDesign
import PlopScreens
import PlopStore
import SwiftUI

/// "활동 기록": 보고 있는 프로젝트의 스레드를 늦게 움직인 것부터.
struct LateSheet: View {
    let studio: Studio
    let close: () -> Void
    @Environment(Plop.self) private var plop

    var body: some View {
        SheetFrame(say("활동 기록"), close: close) {
            VStack(alignment: .leading, spacing: 8) {
                ForEach(studio.late(plop)) { row in
                    SheetRow(row.title, .talk, sub: [row.updated.map { Moment.ago($0) }, row.line].compactMap(\.self).joined(separator: "    ")) {
                        studio.go(.thread(row.id))
                    }
                }
                SheetRow(say("전체 활동 기록"), .history) { studio.openTalk() }
            }
        }
    }
}

extension Studio {
    /// 보고 있는 스레드 하나, 방이면 그 프로젝트의 것 모두. 늦게 움직인 것부터.
    func late(_ plop: Plop) -> [Bench] {
        let rows = plop.threads.bench.value ?? []
        if let thread { return rows.filter { $0.id == thread } }
        guard let project = project(plop), !project.isEmpty else { return Self.latest(rows) }
        return Self.latest(plop.threads.board.rooms[project] ?? [])
    }

    private static func latest(_ rows: [Bench]) -> [Bench] { rows.sorted { ($0.updated ?? .distantPast) > ($1.updated ?? .distantPast) } }
}
