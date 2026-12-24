#if os(macOS)
import PlopData
import PlopDesign
import PlopStore
import SwiftUI

/// Mac 첫 화면의 오른쪽 판: 내 차례와 지난 대화.
struct HomeSide: View {
    let plop: Plop
    @State private var hasTalk = false
    @State private var book = RecordBook()
    @State private var isFinding = false
    @State private var place = ScrollPosition(idType: String.self)

    var body: some View {
        VStack(spacing: 0) {
            HStack(spacing: 4) {
                tab(say("내 차례"), plop.work.count, isOn: !hasTalk) { hasTalk = false }
                tab(say("지난 대화"), 0, isOn: hasTalk) { hasTalk = true }
                Spacer(minLength: 0)
                if hasTalk, !Novel.record.isIn {
                    EmptyView()
                } else if hasTalk {
                    DeskMenu(.dots, say("더 보기")) {
                        [[
                            MenuItem(say("찾기"), .search, chosen: isFinding) { find() },
                            MenuItem(say("새로 시작하기"), .write) { RecordCuts.start(plop) },
                        ]]
                    }
                } else { DeskAllOnce(turns: plop.work.turns) }
            }
            .padding(.leading, 8)
            .padding(.trailing, 6)
            .deskHead()
            if hasTalk, isFinding {
                Field($book.text, say("지난 대화에서 찾기"), .search, focus: $isFinding).padding(.horizontal, 10).padding(.top, 10)
            }
            if hasTalk { RecordList(plop: plop, book: book, place: $place) } else { SideTurns(plop: plop) }
        }
    }

    private func find() {
        isFinding.toggle()
        if !isFinding { book.text = "" }
    }

    private func tab(_ name: String, _ count: Int, isOn: Bool, press: @escaping () -> Void) -> some View {
        Button(action: press) {
            HStack(spacing: 6) {
                Text(name).type(13, isOn ? .semibold : .medium)
                if count > 0 { Text("\(count)").type(12, .medium).monospacedDigit().foregroundStyle(Tone.faint) }
            }
            .padding(.horizontal, 10)
            .frame(height: 30)
        }
        .buttonStyle(DeskStyle(chosen: isOn, radius: 10))
        .accessibilityAddTraits(isOn ? .isSelected : [])
    }
}

private struct SideTurns: View {
    let plop: Plop

    var body: some View {
        let turns = plop.work.turns, results = plop.work.inbox.value?.results ?? []
        ScrollView {
            LazyVStack(alignment: .leading, spacing: 0) {
                if !turns.isEmpty { DeskTurns(turns: turns).padding(.top, 10) }
                if !results.isEmpty {
                    DeskCap(say("새 결과 \(results.count)"))
                    ForEach(results) { DeskFresh(result: $0, isTight: false) }
                }
                if turns.isEmpty, results.isEmpty { SideRest(plop: plop) }
            }
            .padding(.horizontal, 10)
            .padding(.bottom, 20)
        }
        .scrollIndicators(.never)
        .task { await plop.work.inbox.watch() }
    }
}

/// 볼 것이 없을 때. 처음 쓰는 사람에게는 해 볼 것들.
private struct SideRest: View {
    let plop: Plop
    @Environment(\.go) private var go

    var body: some View {
        if let first = plop.home.firstRun, first.tasks.contains(where: { !first.done.contains($0) }) {
            DeskCap(say("처음 해 볼 것"))
            if first.hasNoAI { FirstRow(name: say("AI 잇기"), icon: .spark) { go(.settings(.ai)) } }
            ForEach(first.tasks, id: \.self) { task in
                FirstRow(name: Self.name(task), icon: Self.icon(task), isDone: first.done.contains(task)) { start(task) }
                    .disabled(first.done.contains(task) || task != .phone && first.hasNoAI)
            }
            Button(say("그만 보기")) { plop.closeFirstRun() }
                .buttonStyle(DimStyle()).type(13).foregroundStyle(Tone.muted).padding(.leading, 12).padding(.top, 8)
        } else {
            // 닿지 않을 때는 없는 것이 아니라 모르는 것이다
            Text(plop.reach == .live && plop.isTold ? say("다 확인했어요") : say("연결되면 보여 드려요")).type(14)
                .foregroundStyle(Tone.muted).frame(maxWidth: .infinity).padding(.top, 96)
        }
    }

    private func start(_ task: FirstRun.Task) {
        switch task {
        case .send: plop.pens[.home].put(say("일정을 정리하는 법 알려 줘"))
        case .phone: go(.settings(.phones))
        case .schedule: go(.auto(.bookings))
        }
    }

    private static func name(_ task: FirstRun.Task) -> String {
        switch task {
        case .send: say("한 줄 맡겨 보기")
        case .phone: say("아이폰 연결하기")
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

private struct FirstRow: View {
    let name: String
    let icon: Icon
    var isDone = false
    let press: () -> Void

    var body: some View {
        Button(action: press) {
            HStack(spacing: 11) {
                Glyph(icon, 14).foregroundStyle(Tone.muted).frame(width: 20)
                Text(name).type(14, .medium).lineLimit(1)
                Spacer(minLength: 0)
                Glyph(isDone ? .check : .next, 11, .medium).foregroundStyle(Tone.muted)
            }
            .padding(.horizontal, 12)
            .frame(height: 44)
        }
        .buttonStyle(DeskStyle(radius: 12, ink: Tone.text))
        .accessibilityValue(isDone ? say("했어요") : "")
    }
}
#endif
