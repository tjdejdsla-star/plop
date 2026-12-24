#if os(iOS)
import PlopData
import PlopDesign
import PlopStore
import SwiftUI

/// 아이폰의 프로젝트 방. 화면에는 나눈 말만 있고, 나머지는 오른쪽 목록 단추에서 한 겹 들어간다.
struct RoomPhone: View {
    let name: String
    let rename: (String) -> Void
    @State private var renaming = false
    @State private var place = ScrollPosition()
    @State private var flow = RoomFlow()
    /// 더 불러온 앞의 것들.
    @State private var before: [Room] = []
    @State private var hasMore: Bool?
    @State private var loading = false
    @Environment(Plop.self) private var plop
    @Environment(\.go) private var go

    var body: some View {
        Leaf(name, .plain, emblem: true) {
            Loaded(plop.projects.room(name)) { page in
                talk(page)
            } wait: {
                Color.clear.frame(maxWidth: .infinity, maxHeight: .infinity)
            }
            .topBar { if renaming { RenameField(name) { renaming = false } save: { rename($0) }.padding(.horizontal, Space.side) } }
            .bottomBar { WriteBar(.room(name)) { _ in place.scrollTo(edge: .bottom) } }
        } tail: {
            Menu { MenuLines(menu) } label: {
                Glyph(.steps, 17, .medium).foregroundStyle(Tone.strong).frame(width: Extent.touch, height: Extent.touch).glass(Circle(), interactive: true)
            }
            .accessibilityLabel(say("스레드 목록과 나눠 맡기기"))
        }
    }

    private var sending: [Sending] { plop.projects.sending[name] ?? [] }

    private func talk(_ page: RoomPage) -> some View {
        ScrollView {
            LazyVStack(alignment: .leading, spacing: 24) {
                if hasMore ?? page.hasMore, let first = (before.first ?? page.items.first)?.at { earlier(than: first) }
                if page.items.isEmpty, sending.isEmpty { hand }
                ForEach(flow.turns) { RoomTurn(turn: $0, flow: flow, name: name) }
                ForEach(sending) { RoomGoing(sending: $0) }
                if sending.contains(where: { $0.state != .waiting && !$0.hasFailed }) { RoomWater { ThinkingDots() } }
            }
            .frame(maxWidth: Extent.home)
            .padding(.horizontal, Space.side)
            .padding(.top, Space.small)
            .padding(.bottom, Space.tight)
            .frame(maxWidth: .infinity)
        }
        .lifts()
        .toBottom($place, last: sending.last?.id ?? flow.turns.last?.id)
        .onChange(of: page.items, initial: true) { lay(page) }
        .onChange(of: before) { lay(page) }
    }

    private func lay(_ page: RoomPage) { flow = RoomFlow(before + page.items) }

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
                    let known = Set(before.map(\.id))
                    before = page.items.filter { !known.contains($0.id) } + before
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
    private var menu: [[MenuItem]] {
        let isPinned = plop.projects.cards.value?.first { $0.name == name }?.isPinned ?? false
        let acts = ProjectActs(name: name, isPinned: isPinned, plop: plop, go: go, rename: { renaming = true }, gone: { go(.projects) })
        return [
            [MenuItem(say("스레드에 나눠 맡기기"), .branch) { go(.room(name, .hand)) }],
            flow.threads.map { line in MenuItem(line.title) { go(.thread(line.id)) } },
        ] + (Novel.menus.isIn ? [
            [
                MenuItem(say("스레드 모두 보기"), .talk) { go(.room(name, .threads)) },
                MenuItem(say("만든 것"), .made) { go(.made(in: name)) },
                MenuItem(say("파일"), .folder) { go(.room(name, .files)) },
                MenuItem(say("기억"), .plain) { go(.room(name, .know)) },
                MenuItem(say("프로젝트 관리"), .settings) { go(.room(name, .setup)) },
                MenuItem(say("더 보기"), .dots, under: acts.groups),
            ],
        ] : [])
    }
}

/// 방에서 한 겹 들어간 화면: 스레드 모두, 나눠 맡기기, 파일, 기억, 설정.
struct RoomSide: View {
    let name: String
    let part: Place.Part
    let rename: (String) -> Void
    @State private var hand = Hand()
    @Environment(Plop.self) private var plop
    @Environment(\.go) private var go
    @Environment(\.leave) private var leave

    var body: some View {
        Leaf(title, .plain) {
            switch part {
            case .threads: threads
            case .hand: Loaded(plop.threads.bench) { _ in HandOut(name: name, rows: rows) { _ in leave?() } } wait: { LinesWait() }
            case .files: RoomFiles(name: name) { go(.room(name, .setup)) }
            case .know: RoomKnow(name: name)
            case .setup: RoomSetup(name: name, rename: rename) { go(.projects) }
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
        case .hand: say("보낼 곳")
        case .files: say("파일")
        case .know: say("기억")
        case .setup: say("프로젝트 관리")
        }
    }

    private var rows: [Bench] { plop.threads.board.rooms[name] ?? [] }

    private var threads: some View {
        Loaded(plop.threads.bench) { _ in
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
