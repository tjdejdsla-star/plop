#if os(macOS)
import PlopData
import PlopDesign
import PlopStore
import PlopText
import SwiftUI

/// 프로젝트가 없는 자리("그 밖의 일"). 모든 스레드의 앞쪽과 plop 과 방금 나눈 말을 보이고, 쓰는 칸은 plop 에게 간다.
struct PlainDesk: View {
    @State private var place = ScrollPosition(idType: String.self)
    @Environment(Plop.self) private var plop
    @Environment(\.newProject) private var newProject

    var body: some View {
        let rows = plop.threads.board.rows(in: ""), turns = plop.work.turns
        DeskTalk(.home, turn: turns.first, turns: turns.count, last: said.last?.id, isLong: false, place: $place) {
            DeskName("plop") { DeskCounts(rows: rows) } tail: {}
            if rows.isEmpty, said.isEmpty { DeskPill(say("새 프로젝트"), isMain: true, action: newProject) }
            if !rows.isEmpty { WorkRows(rows: rows.prefix(8).map { WorkRows.Work($0) }) }
            ForEach(said) { row($0) }
        }
        .task { await plop.threads.bench.watch() }
        // 여기서 읽은 답을 홈의 물방울이 또 말하지 않는다
        .onChange(of: plop.home.answering == nil ? plop.home.reply?.id : nil, initial: true) { _, id in
            if let id { UserDefaults.standard.set(id, forKey: HomeTelling.key(plop)) }
        }
    }

    /// 날짜 줄은 뺀다. 여기서는 마지막 몇 마디만 본다.
    private var said: [Home.Row] {
        plop.home.rows.filter { if case .day = $0 { false } else { true } }.suffix(12)
    }

    @ViewBuilder private func row(_ row: Home.Row) -> some View {
        switch row {
        case .day: EmptyView()
        case .sending(let line): RoomSending(sending: line)
        case .talk(let talk) where talk.kind == .me: mine(talk.text)
        case .talk(let talk):
            VStack(alignment: .leading, spacing: 7) {
                if !talk.text.isEmpty { Snippet(Writing(talk.text)).padding(.vertical, TalkSize.bare).frame(maxWidth: .infinity, alignment: .leading) }
                if !talk.isDone { PlopDesign.Mark.running }
            }
        }
    }

    private func mine(_ text: String) -> some View {
        Text(text).textSelection(.enabled).modifier(MinePlate()).frame(maxWidth: .infinity, alignment: .trailing)
    }
}
#endif
