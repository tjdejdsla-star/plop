import PlopData
import PlopDesign
import PlopStore
import SwiftUI

/// 넓은 창의 오른쪽 칸: 내 차례와 대화 기록.
struct HomeSide: View {
    enum Part: Hashable { case turns, record }

    let plop: Plop
    @State private var part = Part.turns
    @State private var book = RecordBook()
    @State private var place = ScrollPosition(idType: String.self)

    var body: some View {
        VStack(alignment: .leading, spacing: 0) {
            Chooser($part, [Choice(.turns, say("내 차례"), count: plop.work.count), Choice(.record, say("대화 기록"))])
                .padding(.horizontal, Space.medium)
                .frame(minHeight: Extent.bar)
            switch part {
            case .turns: SideTurns(plop: plop)
            case .record: RecordList(plop: plop, book: book, place: $place)
            }
        }
        .frame(maxHeight: .infinity, alignment: .top)
        .background(Tone.side)
        .overlay(alignment: .leading) { Rectangle().fill(Tone.line).frame(width: 1) }
    }
}

private struct SideTurns: View {
    let plop: Plop
    @Environment(\.go) private var go

    var body: some View {
        let turns = plop.work.turns, results = plop.work.inbox.value?.results ?? []
        ScrollView {
            LazyVStack(alignment: .leading, spacing: Space.small) {
                // 여기서는 ⏎ 로 답하지 않는다. 글쇠는 쓰는 칸의 것이다
                ForEach(turns) { TurnCard($0, .small) }
                if !results.isEmpty {
                    SectionHead(say("새 결과"), count: results.count).padding(.horizontal, Space.small).padding(.top, Space.medium)
                    ForEach(results) { result in
                        Row(result.title, sub: result.chat?.end?.head ?? result.chat?.line, mark: .fresh, note: result.at.map { Moment.ago($0) }) { open(result) }
                    }
                }
                if turns.isEmpty, results.isEmpty { SideRest(plop: plop) }
            }
            .padding(Space.medium)
            .animation(Move.small, value: turns.map(\.id))
        }
        .livelyScroll()
        .task { await plop.work.inbox.watch() }
    }

    private func open(_ result: Inbox.Result) {
        if let thread = result.chat?.id { go(.thread(thread)) } else if let job = result.job { go(.result(job)) }
        plop.seen(result)
    }
}

/// 볼 것이 없을 때. 처음 쓰는 사람에게는 해 볼 것들.
private struct SideRest: View {
    let plop: Plop
    @Environment(\.go) private var go

    var body: some View {
        if let first = plop.home.firstRun, first.tasks.contains(where: { !first.done.contains($0) }) {
            SectionHead(say("처음 해 볼 것")).padding(.horizontal, Space.small)
            if first.hasNoAI { Row(say("AI 잇기"), .spark, opens: true) { go(.settings(.ai)) } }
            ForEach(first.tasks, id: \.self) { task in
                Row(Self.name(task), Self.icon(task), opens: !first.done.contains(task)) { start(task) } tail: {
                    if first.done.contains(task) { Glyph(.check, 12, .semibold).foregroundStyle(Tone.muted) }
                }
                .disabled(first.done.contains(task))
            }
            WordButton(say("그만 보기"), step: .sub) { plop.closeFirstRun() }.padding(.horizontal, Space.medium)
        } else {
            // 닿지 않을 때는 없는 것이 아니라 모르는 것이다
            Text(plop.reach == .live && plop.isTold ? say("다 확인했어요") : say("연결되면 보여 드려요")).type(.sub).foregroundStyle(Tone.faint).frame(maxWidth: .infinity).padding(.top, 96)
        }
    }

    private func start(_ task: FirstRun.Task) {
        switch task {
        case .send: plop.pens[.home].put(say("이번 주말에 갈 만한 전시를 세 곳 찾아 줘"))
        case .phone: go(.settings(.phones))
        case .schedule: go(.booking(nil))
        }
    }

    private static func name(_ task: FirstRun.Task) -> String {
        switch task {
        case .send: say("한 줄 맡겨 보기")
        case .phone: say("아이폰 잇기")
        case .schedule: say("예약 하나 만들기")
        }
    }

    private static func icon(_ task: FirstRun.Task) -> Icon {
        switch task {
        case .send: .write
        case .phone: .phone
        case .schedule: .auto
        }
    }
}
