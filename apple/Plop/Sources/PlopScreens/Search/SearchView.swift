import PlopData
import PlopDesign
import PlopStore
import SwiftUI

/// 스레드, 프로젝트, 메모, 결과, 파일, 설정을 한 번에.
public struct SearchView: View {
    public init() {}

    public var body: some View { Leaf(say("찾기"), .bare) { SearchPanel() } }
}

/// 찾는 칸과 찾은 것. Mac 의 ⌘K 판과 아이폰의 찾기 화면이 함께 쓴다.
///
///     SearchPanel { isOpen = false }   // 고르거나 esc 를 누르면 닫는다
public struct SearchPanel: View {
    private let close: (() -> Void)?
    @Environment(Plop.self) private var plop
    @Environment(\.go) private var go
    @State private var groups: [MatchGroup] = []
    @State private var open: Set<String> = []
    @State private var chosen: String?
    @State private var others: [Outside] = []
    @State private var typing = true
    @State private var bringing: String?
    @State private var commands: [Command] = []
    @State private var settings: [SettingItem] = []
    @AppStorage(Taste.Key.light) private var light = Taste.Light.system

    public init(close: (() -> Void)? = nil) { self.close = close }

    public var body: some View {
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
            .task { await plop.threads.bench.watch() }
            .task { await plop.projects.cards.watch() }
            .task { await plop.memos.page.watch() }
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

    #if os(iOS)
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
    #else
    private func page(_ search: Search) -> some View {
        list
            .frame(maxWidth: .infinity, maxHeight: .infinity)
            .topBar { head(search) }
    }

    // MARK: 찾는 칸

    private func head(_ search: Search) -> some View {
        @Bindable var search = search
        return VStack(alignment: .leading, spacing: Space.small) {
            Field($search.text, say("무엇이든 찾기"), .search, focus: $typing) { press(current) }
            if !search.text.isEmpty { Chooser($search.place, Self.places.map { Choice($0.kind, $0.name) }) }
        }
        .frame(maxWidth: Extent.home, alignment: .leading)
        .padding(.horizontal, Space.small + Space.tight)
        .padding(.vertical, Space.small)
        .frame(maxWidth: .infinity)
    }

    #endif

    private static let places: [(kind: Found.Kind?, name: String)] = [
        (nil, say("모두")), (.plop, say("결과")), (.talk, say("대화")), (.file, say("파일")), (.photo, say("사진")),
    ]

    // MARK: 찾은 것

    #if os(macOS)
    private var list: some View {
        ScrollViewReader { scroll in
            Lines {
                ForEach(groups) { group in
                    head(group)
                    ForEach(group.shown(open)) { hit in
                        MatchRow(hit: hit, chosen: hit.id == current?.id, isBusy: bringing == hit.id) { press(hit) }.id(hit.id)
                    }
                }
                foot
            }
            .onChange(of: chosen) { if let chosen { scroll.scrollTo(chosen) } }
        }
    }

    private func head(_ group: MatchGroup) -> some View {
        SectionHead(group.title, count: group.hits.count > MatchGroup.short ? group.hits.count : 0) {
            if group.id == "recent" {
                GlassButton(say("비우기"), size: .small) {
                    plop.search.forget()
                    gather()
                }
            } else if group.hits.count > MatchGroup.short {
                GlassButton(open.contains(group.id) ? say("접기") : say("더 보기"), size: .small) { flip(group.id) }
            }
        }
        .padding(.horizontal, Space.medium)
        .padding(.top, Space.medium)
        .padding(.bottom, Space.tight)
    }

    #endif

    @ViewBuilder private var foot: some View {
        let search = plop.search
        if !search.text.isEmpty {
            if search.isLooking, groups.isEmpty {
                SkeletonRows(4)
            } else {
                if groups.isEmpty { Blank(say("“\(search.text)”에 맞는 것이 없어요"), .search, sub: search.line ?? say("다른 말로 찾아보세요")).padding(.top, pick(0, 40)) }
                #if os(iOS)
                Button { press(ask) } label: { SearchLine(title: ask.title, sub: ask.sub, isFirst: true) { Glyph(.write, 18).foregroundStyle(Tone.muted) } }
                    .buttonStyle(PressStyle())
                    .padding(.top, Space.wide)
                #else
                MatchRow(hit: ask, chosen: current?.id == ask.id, isBusy: false) { press(ask) }.id(ask.id).padding(.top, Space.small)
                #endif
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
        var new = search.text.isEmpty ? Matches.idle(search.recent, commands: commands, others: others) : Matches.found(search, commands: commands, settings: settings)
        #if os(iOS)
        new = search.text.isEmpty ? new.filter { $0.id == "outside" } : Matches.phone(new)
        #endif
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
        go(place)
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

#if os(macOS)
private struct MatchRow: View {
    let hit: Match
    let chosen: Bool
    let isBusy: Bool
    let action: () -> Void

    var body: some View {
        Row(hit.title, sub: hit.sub, note: hit.note, chosen: chosen, action: action) { lead } tail: { if isBusy { ProgressView().controlSize(.small) } }
    }

    @ViewBuilder private var lead: some View {
        switch hit.look {
        case .mark(let mark): mark
        case .icon(let icon): RowIcon(icon, chosen: false)
        case .photo(let media, _):
            Photo(media.path, width: PlopDesign.Mark.slot, height: PlopDesign.Mark.slot, words: hit.title).clipShape(RoundedRectangle(cornerRadius: 4))
        case .engine(let ai): EngineDot(ai.dot, side: 8).frame(width: PlopDesign.Mark.slot)
        case .project(let name): ProjectMark(name).foregroundStyle(Tone.muted).frame(width: PlopDesign.Mark.slot)
        }
    }
}
#endif
