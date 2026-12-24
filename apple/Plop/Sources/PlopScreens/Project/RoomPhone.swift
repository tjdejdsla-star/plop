#if os(iOS)
import PlopData
import PlopDesign
import PlopStore
import SwiftUI

/// 아이폰의 프로젝트 방. 화면에는 나눈 말만 있고, 나머지는 오른쪽 목록 단추에서 한 겹 들어간다.
struct RoomPhone: View {
    let name: String
    @State private var place = ScrollPosition()
    @State private var flow = RoomFlow()
    /// 받은 것 모두. 새로 받은 쪽에서 앞이 밀려나도 읽던 글은 그 자리에 있다.
    @State private var items: [Room] = []
    @State private var hasMore: Bool?
    @State private var loading = false
    @Environment(Plop.self) private var plop
    @Environment(\.go) private var go
    @Environment(\.sure) private var sure

    var body: some View {
        Leaf(name, .plain, emblem: true) {
            Loaded(plop.projects.room(name), asLine: Space.side) { page in
                talk(page)
            } wait: {
                Color.clear.frame(maxWidth: .infinity, maxHeight: .infinity)
            }
            .bottomBar { dock }
        } tail: {
            Menu { menu } label: {
                Glyph(.steps, 17, .medium).foregroundStyle(Tone.strong).frame(width: Extent.touch, height: Extent.touch).glass(Circle(), interactive: true)
            }
            .accessibilityLabel(say("스레드 목록과 나눠 맡기기"))
        }
        // 알림이나 메모에서 곧장 오면 프로젝트 목록을 받은 적이 없어 고정한 것도 고정하지 않은 것으로 보인다
        .task { plop.projects.cards.know() }
    }

    @ViewBuilder private var dock: some View {
        let aims = plop.pens[.room(name)].targets
        if !aims.isEmpty { ScopePill(name: name, aims: aims).frame(maxWidth: .infinity) }
        WriteBar(.room(name), aims.isEmpty ? nil : say("공통 요청")) { _ in place.scrollTo(edge: .bottom) }
    }

    private var sending: [Sending] { plop.projects.sending[name] ?? [] }

    private func talk(_ page: RoomPage) -> some View {
        ScrollView {
            LazyVStack(alignment: .leading, spacing: 24) {
                if hasMore ?? page.hasMore, let first = items.first?.at { earlier(than: first) }
                if page.items.isEmpty, sending.isEmpty { hand }
                ForEach(flow.turns) { RoomTurn(turn: $0, flow: flow, name: name) }
                ForEach(sending) { RoomGoing(sending: $0) }
                if sending.contains(where: { $0.state != .waiting && !$0.hasFailed }) { RoomWait() }
            }
            .frame(maxWidth: Extent.home)
            .padding(.horizontal, Space.side)
            .padding(.top, Space.small)
            .padding(.bottom, Space.tight)
            .frame(maxWidth: .infinity)
        }
        .lifts()
        .toBottom($place, away: 40, last: sending.last?.id ?? flow.turns.last?.id, news: news)
        .onChange(of: page.items, initial: true) { lay(items.joined(page.items)) }
    }

    /// 위를 읽는 동안 맨 아래에 무엇이 새로 왔나.
    private var news: PlopDesign.Mark {
        switch flow.turns.last?.item {
        case .ask(_, _, _, true, _, _): .turn
        case .reply(_, _, true, _): .running
        default: .fresh
        }
    }

    private func lay(_ new: [Room]) {
        items = new
        flow = RoomFlow(new)
    }

    private var hand: some View {
        Button { go(.room(name, .hand)) } label: {
            HStack(spacing: Space.small) {
                Glyph(.branch, 16, .medium)
                Text(say("스레드에 나눠 맡기기")).type(.body, .medium)
            }
            .foregroundStyle(Tone.strong)
            .frame(minHeight: Extent.touch)
            .contentShape(Rectangle())
        }
        .buttonStyle(.plain)
    }

    private func earlier(than first: Date) -> some View {
        Button {
            loading = true
            Task {
                if let page = await plop.projects.older(name, than: first) {
                    lay(page.items.joined(items))
                    hasMore = page.hasMore && !page.items.isEmpty
                }
                loading = false
            }
        } label: {
            Text(loading ? say("불러오는 중") : say("이전 내용 보기")).type(.sub).foregroundStyle(Tone.faint)
                .frame(maxWidth: .infinity, minHeight: Extent.touch)
                .contentShape(Rectangle())
        }
        .buttonStyle(.plain)
        .disabled(loading)
    }

    /// 나눠 맡기기와 이 방에서 맡긴 스레드가 먼저, 방의 다른 것은 그 뒤에.
    @ViewBuilder private var menu: some View {
        Button(say("스레드에 나눠 맡기기"), systemImage: Icon.branch.rawValue) { go(.room(name, .hand)) }
        Divider()
        if flow.threads.isEmpty { Text(say("스레드 없음")) }
        ForEach(flow.threads) { line in Button(line.title) { go(.thread(line.id)) } }
        Divider()
        MenuLines([
            [
                MenuItem(say("스레드 모두 보기"), .talk) { go(.room(name, .threads)) },
                MenuItem(say("만든 것"), .made) { go(.made(in: name)) },
                MenuItem(say("파일"), .folder) { go(.room(name, .files)) },
                MenuItem(say("기억"), .plain) { go(.room(name, .know)) },
                MenuItem(say("프로젝트 관리"), .settings) { go(.room(name, .setup)) },
                MenuItem(say("더 보기"), .dots, under: acts.groups),
            ]
        ])
    }

    private var acts: ProjectActs {
        let isPinned = plop.projects.cards.value?.first { $0.name == name }?.isPinned ?? false
        return ProjectActs(name: name, isPinned: isPinned, plop: plop, go: go, sure: sure, renamed: { go(.room($0)) }, gone: { go(.projects) })
    }
}

/// 방에서 한 겹 들어간 화면: 스레드 모두, 나눠 맡기기, 파일, 기억, 설정.
struct RoomSide: View {
    let name: String
    let part: Place.Part
    @State private var hand = Hand()
    @Environment(Plop.self) private var plop
    @Environment(\.go) private var go

    var body: some View {
        switch part {
        case .hand, .fresh: RoomScope(name: name, isNew: part == .fresh)
        default: page
        }
    }

    private var page: some View {
        Leaf(title, .plain) {
            switch part {
            case .threads: threads
            case .hand, .fresh: EmptyView()
            case .files: RoomFiles(name: name) { go(.room(name, .setup)) }
            case .know, .note: RoomKnow(name: name)
            case .setup: RoomSetup(name: name) { go(.room($0)) } gone: { go(.projects) }
            }
        } tail: {
            if part == .threads {
                BarMenu(.dots, say("더 보기")) {
                    [[
                        MenuItem(say("새 스레드"), .write) { go(.newThread(project: name)) },
                        MenuItem(say("스레드에 나눠 맡기기"), .branch) { go(.room(name, .hand)) },
                        MenuItem(say("여러 개 고르기"), .check) { hand.picked = [] },
                    ]]
                }
            }
        }
    }

    private var title: String {
        switch part {
        case .threads: say("스레드")
        case .hand, .fresh: say("보낼 곳")
        case .files: say("파일")
        case .know, .note: say("기억")
        case .setup: say("프로젝트 관리")
        }
    }

    private var rows: [Bench] { plop.threads.board.rooms[name] ?? [] }

    private var threads: some View {
        Loaded(plop.threads.bench, asLine: Space.side) { _ in
            if rows.isEmpty {
                Blank(say("아직 스레드가 없어요"), .work, sub: say("할 일을 맡기면 이 프로젝트의 스레드가 생겨요")) {
                    GlassButton(say("새 스레드"), .write) { go(.newThread(project: name)) }
                }
                .frame(maxHeight: .infinity, alignment: .top)
            } else {
                Lines {
                    ForEach(rows) { ThreadRow($0, hand, names: false, isTwin: plop.threads.board.twins.contains($0.id)) }
                }
                .contentMargins(.top, Space.small, for: .scrollContent)
                    .bottomBar { if let picked = hand.picked { PickBar(picked: picked, hand: hand) } }
                    .refreshable { await plop.threads.bench.reload() }
            }
        } wait: {
            LinesWait()
        }
    }
}
#endif
