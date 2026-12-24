#if os(iOS)
import PlopData
import PlopDesign
import PlopStore
import SwiftUI

/// 스레드, 프로젝트, 메모, 결과, 파일, 설정을 한 번에.
public struct SearchView: View {
    public init() {}

    public var body: some View { Leaf(say("찾기"), .bare) { SearchPanel() } }
}

/// 찾는 칸과 찾은 것. Mac 의 것은 `SearchDesk`.
struct SearchPanel: View {
    private let close: (() -> Void)?
    @Environment(Plop.self) private var plop
    @Environment(\.go) private var go
    @Environment(\.stand) private var stand
    @State private var groups: [MatchGroup] = []
    @State private var open: Set<String> = []
    @State private var chosen: String?
    @State private var others: [Outside] = []
    @State private var typing = true
    @State private var bringing: String?
    @State private var commands: [Command] = []
    @State private var settings: [SettingItem] = []
    @AppStorage(Taste.Key.light) private var light = Taste.Light.system

    init(close: (() -> Void)? = nil) { self.close = close }

    var body: some View {
        let search = plop.search
        page(search)
            .onKeyPress(.upArrow) { step(-1) }
            .onKeyPress(.downArrow) { step(1) }
            .onKeyPress(.escape) { leave() }
            .onChange(of: search.text) { open = [] }
            .onChange(of: Seen(search)) { gather() }
            .onChange(of: plop.threads.bench.value) { search.renew() }
            .onChange(of: plop.projects.cards.value) { search.renew() }
            .onChange(of: plop.memos.page.value) { search.renew() }
            .onChange(of: plop.auto.addons.value) { search.renew() }
            .task { await plop.threads.bench.watch() }
            .task { await plop.projects.cards.watch() }
            .task { await plop.memos.page.watch() }
            .task { await plop.auto.addons.watch() }
            .task {
                commands = Command.all()
                settings = SettingItem.all
                #if DEBUG
                if let typed = UserDefaults.standard.string(forKey: "typed") { search.text = typed }
                #endif
                gather()
                search.warm()
                others = await search.others()
                gather()
            }
    }

    private func page(_ search: Search) -> some View {
        @Bindable var search = search
        return VStack(spacing: 0) {
            SearchField(text: $search.text) { search.keep() }
            Lines {
                if search.text.isEmpty {
                    SearchIdle(recent: search.recent, rows: Matches.latest(plop.threads.bench.value ?? [])) { search.text = $0 } forget: { search.forget() }
                }
                ForEach(groups) { group in
                    SearchGroup(group: group, isFirst: group.id == groups.first?.id && !search.text.isEmpty, isOpen: open.contains(group.id), bringing: bringing) { flip(group.id) } press: { press($0) }
                }
                foot
            }
            .scrollDismissesKeyboard(.interactively)
        }
        .frame(maxWidth: .infinity, maxHeight: .infinity, alignment: .top)
        .overlay(alignment: .topTrailing) { if !search.text.isEmpty { places(search).offset(y: -Extent.bar + 4).padding(.trailing, Space.small) } }
    }

    /// 찾을 곳을 좁히는 메뉴. 글이 있을 때만 나온다.
    private func places(_ search: Search) -> some View {
        BarMenu(.dots, say("찾을 곳")) {
            [Self.places.map { one in MenuItem(one.name, chosen: search.place == one.kind) { search.place = one.kind } }]
        }
    }

    private static let places: [(kind: Found.Kind?, name: String)] = [
        (nil, say("모두")), (.plop, say("결과")), (.talk, say("대화")), (.file, say("파일")), (.photo, say("사진")),
    ]

    // MARK: 찾은 것

    @ViewBuilder private var foot: some View {
        let search = plop.search
        if !search.text.isEmpty {
            if search.isLooking, groups.isEmpty {
                SkeletonRows(4)
            } else {
                if groups.isEmpty { Blank(say("“\(search.text)”와 맞는 것이 없어요"), .search, sub: search.line ?? say("다른 말로 찾아보세요")).padding(.top, 40) }
                Button { press(ask) } label: { SearchLine(title: ask.title, sub: ask.sub, isFirst: true) { Glyph(.write, 18).foregroundStyle(Tone.muted) } }
                    .buttonStyle(PressStyle())
                    .padding(.top, Space.wide)
            }
        }
    }

    private var ask: Match {
        let text = plop.search.text
        return Match(id: "ask", title: say("“\(text)” 맡기기"), sub: say("새 스레드로 바로 시작해요"), look: .icon(.send), deed: .ask(text))
    }

    // MARK: 고르기

    /// 화살표로 옮길 수 있는 차례.
    private var order: [Match] { groups.flatMap { $0.shown(open) } + (plop.search.text.isEmpty ? [] : [ask]) }

    /// 치는 동안에는 늘 맨 위의 것. 아직 아무것도 안 쳤으면 아무것도 고르지 않는다.
    private var current: Match? {
        let order = order
        return order.first { $0.id == chosen } ?? (plop.search.text.isEmpty ? nil : order.first)
    }

    private func gather() {
        let search = plop.search
        let new = search.text.isEmpty
            ? Novel.outside.isIn ? Matches.idle(search.recent, commands: commands, others: others).filter { $0.id == "outside" } : []
            : Matches.phone(Matches.found(search, commands: commands, settings: settings))
        if groups != new { groups = new }
    }

    private func flip(_ id: String) { open.formSymmetricDifference([id]) }

    private func step(_ by: Int) -> KeyPress.Result {
        let order = order
        guard !order.isEmpty else { return .ignored }
        let now = current.flatMap { hit in order.firstIndex { $0.id == hit.id } }
        chosen = order[now.map { min(max($0 + by, 0), order.count - 1) } ?? 0].id
        return .handled
    }

    private func leave() -> KeyPress.Result {
        if !plop.search.text.isEmpty { plop.search.text = "" } else if let close { close() } else { return .ignored }
        return .handled
    }

    private func press(_ hit: Match?) {
        guard let hit else { return }
        switch hit.deed {
        case .type(let text): plop.search.text = text
        case .go(let place): finish(place)
        case .ask(let text):
            plop.send(Line(text))
            finish(.home)
        case .light(let new): light = new
        case .hold(let on):
            plop.hold(on)
            plop.remark(on ? say("새 일을 시작하지 않아요. 하던 일은 끝까지 해요") : say("다시 시작했어요"))
        case .stopAll: plop.stopAll()
        case .manner: break
        case .deed: break
        case .bring(let one):
            guard bringing == nil else { return }
            bringing = hit.id
            Task {
                if let thread = await plop.bring(one) { finish(.thread(thread)) }
                bringing = nil
            }
        }
    }

    private func finish(_ place: Place) {
        plop.search.keep()
        close?()
        switch place {
        // 찾기를 거두고 제 목록 위에 연다. 뒤로 가면 그 목록이다
        case .room, .memo, .auto: stand(place)
        default: go(place)
        }
    }
}

/// 묶음을 다시 지어야 하는 때. 가게의 값이 바뀐 것만 본다.
private struct Seen: Equatable {
    let text: String
    let place: Found.Kind?
    let near: Search.Near
    let results: [Found]
    let outside: [Outside]

    init(_ search: Search) {
        text = search.text
        place = search.place
        near = search.near
        results = search.results
        outside = search.outside
    }
}
#endif
