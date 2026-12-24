#if os(macOS)
import PlopData
import PlopDesign
import PlopStore
import SwiftUI

/// 찾기에서 이름으로 부르는, 창이 하는 일.
public struct SearchDeed {
    let title: String
    let words: String
    let icon: Icon
    let run: () -> Void

    /// words 는 화면에 보이지 않고 찾을 때만 쓰인다.
    public init(_ title: String, _ icon: Icon, _ words: String, run: @escaping () -> Void) {
        self.title = title
        self.icon = icon
        self.words = words
        self.run = run
    }
}

/// ⌘K 의 판: 한 칸에서 스레드, 프로젝트, 만든 것, 메모, 자동화, 명령, 설정, 파일까지. ">" 로 시작하면 명령만 나온다.
public struct SearchDesk: View {
    private let root: String?
    private let deeds: [SearchDeed]
    private let close: () -> Void
    @Environment(Plop.self) private var plop
    @Environment(\.go) private var go
    @State private var groups: [MatchGroup] = []
    @State private var chosen: String?
    @State private var others: [Outside] = []
    @State private var bringing: String?
    @State private var commands: [Command] = []
    @State private var settings: [SettingItem] = []
    @State private var tree: Tree?
    @State private var isStopping = false
    @AppStorage(Taste.Key.light) private var light = Taste.Light.system
    @AppStorage(Taste.Key.manner) private var manner = Taste.Manner.detail

    /// root 는 보고 있는 프로젝트. 있으면 그 폴더의 파일 안까지 찾는다.
    public init(root: String? = nil, deeds: [SearchDeed] = [], close: @escaping () -> Void = {}) {
        self.root = root
        self.deeds = deeds
        self.close = close
    }

    public var body: some View {
        let search = plop.search
        VStack(spacing: 0) {
            SearchHead(search: search, press: { press(current) }, step: step, close: close)
            SearchHits(groups: groups, chosen: current?.id, bringing: bringing, press: press)
        }
        .confirm($isStopping, say("하던 일과 기다리던 일을 모두 멈출까요?"), yes: say("모두 멈추기")) {
            close()
            plop.stopAll()
        }
        .onChange(of: search.text) {
            chosen = nil
            tree?.word = isAsking(search.text) ? search.text : ""
        }
        .onChange(of: Seen(search, tree)) { gather() }
        .onChange(of: plop.threads.bench.value) { search.renew(); gather() }
        .onChange(of: plop.projects.cards.value) { search.renew() }
        .onChange(of: plop.memos.page.value) { search.renew() }
        .task { await plop.threads.bench.watch() }
        .task { await plop.projects.cards.watch() }
        .task { await plop.memos.page.watch() }
        .task { await ready(search) }
    }

    private func ready(_ search: Search) async {
        commands = Command.desk(deeds, manner)
        settings = SettingItem.all
        tree = root.map { plop.files.tree(Root.project($0).text) }
        #if DEBUG
        if let typed = UserDefaults.standard.string(forKey: "typed") { search.text = typed }
        #endif
        gather()
        search.warm()
        others = await search.others()
        gather()
    }

    /// 파일 안까지 찾는 것은 두 글자부터. 한 글자는 너무 많이 걸린다.
    private func isAsking(_ text: String) -> Bool { !text.hasPrefix(">") && text.trimmingCharacters(in: .whitespaces).count > 1 }

    private func gather() {
        let search = plop.search
        let new = search.text.isEmpty
            ? Matches.rest(plop.threads.bench.value ?? [], others, search.recent)
            : Matches.desk(search, commands: commands, settings: settings, spots: tree?.spots ?? [], root: root)
        if groups != new { groups = new }
    }

    // MARK: 고르기

    private var order: [Match] { groups.flatMap(\.hits) }
    /// 늘 맨 위의 것부터 짚는다.
    private var current: Match? { order.first { $0.id == chosen } ?? order.first }

    private func step(_ by: Int) {
        let order = order
        guard let now = current.flatMap({ hit in order.firstIndex { $0.id == hit.id } }) else { return }
        chosen = order[min(max(now + by, 0), order.count - 1)].id
    }

    private func press(_ hit: Match?) {
        guard let hit else { return }
        switch hit.deed {
        case .type(let text): plop.search.text = text
        case .go(let place): finish { go(place) }
        // 바로 보내지 않고 쓰는 칸에 채워서 연다
        case .ask(let text):
            finish {
                plop.pens[.home].text = text
                plop.pens[.home].isTyping = true
                go(.home)
            }
        case .light(let new): finish { light = new }
        case .hold(let on):
            finish {
                plop.hold(on)
                plop.remark(on ? say("새 일을 시작하지 않아요. 하던 일은 끝까지 해요") : say("다시 시작했어요"))
            }
        case .stopAll: isStopping = true
        case .manner(let new): finish { manner = new }
        case .deed(let title): finish { deeds.first { $0.title == title }?.run() }
        case .bring(let one): bring(one, hit.id)
        }
    }

    private func bring(_ one: Outside, _ id: String) {
        guard bringing == nil else { return }
        bringing = id
        Task {
            if let thread = await plop.bring(one) { finish { go(.thread(thread)) } }
            bringing = nil
        }
    }

    /// 다음 창을 여는 것도 있어 먼저 닫고 한다.
    private func finish(_ run: () -> Void) {
        plop.search.keep()
        plop.search.text = ""
        close()
        run()
    }
}

/// 묶음을 다시 지어야 하는 때. 가게의 값이 바뀐 것만 본다.
private struct Seen: Equatable {
    let text: String
    let place: Found.Kind?
    let near: Search.Near
    let results: [Found]
    let outside: [Outside]
    let spots: [Sighting]

    init(_ search: Search, _ tree: Tree?) {
        text = search.text
        place = search.place
        near = search.near
        results = search.results
        outside = search.outside
        spots = tree?.spots ?? []
    }
}

/// 돋보기와 큰 글의 칸.
private struct SearchHead: View {
    @Bindable var search: Search
    let press: () -> Void
    let step: (Int) -> Void
    let close: () -> Void
    @FocusState private var isTyping: Bool

    var body: some View {
        HStack(spacing: 12) {
            Glyph(.search, 15).foregroundStyle(Tone.muted)
            TextField(say("이름이나 할 일로 찾기"), text: $search.text)
                .textFieldStyle(.plain)
                .type(16)
                .foregroundStyle(Tone.text)
                .focused($isTyping)
                .onKeyPress(.downArrow) { step(1); return .handled }
                .onKeyPress(.upArrow) { step(-1); return .handled }
                .onSubmit(press)
                .onExitCommand(perform: close)
            if !search.text.isEmpty, !search.text.hasPrefix(">"), Novel.dots.isIn {
                DeskMenu(say("찾을 곳")) { [Self.places.map { one in MenuItem(one.name, chosen: search.place == one.kind) { search.place = one.kind } }] } face: {
                    Glyph(.dots, 14).frame(width: 30, height: 30)
                }
                .fixedSize()
            }
        }
        .padding(.horizontal, 20)
        .deskHead(54)
        .onAppear { isTyping = true }
    }

    private static var places: [(kind: Found.Kind?, name: String)] {
        [(nil, say("모두")), (.plop, say("결과")), (.talk, say("대화")), (.file, say("파일")), (.photo, say("사진"))]
    }
}

/// 찾은 것들. 판은 내용만큼만 높고, 많으면 안에서 구른다.
private struct SearchHits: View {
    let groups: [MatchGroup]
    let chosen: String?
    let bringing: String?
    let press: (Match) -> Void
    @State private var height: CGFloat = 0

    var body: some View {
        ScrollViewReader { place in
            ScrollView {
                VStack(alignment: .leading, spacing: 0) {
                    if groups.isEmpty {
                        Text(say("찾은 것이 없어요")).type(14).foregroundStyle(Tone.muted).padding(.horizontal, 12).frame(height: 54)
                    }
                    ForEach(groups) { group in
                        Text(group.title).type(12, .medium).foregroundStyle(Tone.faint)
                            .padding(EdgeInsets(top: group.id == groups.first?.id ? 4 : 12, leading: 10, bottom: 5, trailing: 10))
                            .accessibilityAddTraits(.isHeader)
                        ForEach(group.hits) { hit in
                            HitRow(hit: hit, chosen: hit.id == chosen, isBusy: hit.id == bringing) { press(hit) }.id(hit.id)
                        }
                    }
                }
                .padding(.horizontal, 8)
                .padding(.vertical, 6)
                .onGeometryChange(for: CGFloat.self) { ceil($0.size.height) } action: { height = $0 }
            }
            .scrollBounceBehavior(.basedOnSize)
            .frame(height: min(height, 470))
            .onChange(of: chosen) { if let chosen { place.scrollTo(chosen) } }
        }
    }
}

private struct HitRow: View {
    let hit: Match
    let chosen: Bool
    let isBusy: Bool
    let press: () -> Void

    var body: some View {
        Button(action: press) {
            HStack(spacing: 10) {
                ZStack { lead }.frame(width: 18)
                VStack(alignment: .leading, spacing: 2) {
                    Text(hit.title).type(14, .medium).lineLimit(1)
                    if let sub = hit.sub { Text(sub).type(13).foregroundStyle(Tone.faint).lineLimit(1) }
                }
                .frame(maxWidth: .infinity, alignment: .leading)
                if isBusy { ProgressView().controlSize(.small) }
                if hit.side != nil || hit.note != nil { tail }
            }
            .padding(.horizontal, 8)
            .frame(height: hit.sub == nil ? 40 : 52)
        }
        .buttonStyle(DeskStyle(chosen: chosen, radius: 10, ink: Tone.text))
        .accessibilityElement(children: .combine)
        .accessibilityAddTraits(chosen ? [.isButton, .isSelected] : .isButton)
    }

    private var tail: some View {
        HStack(spacing: 10) {
            Text(hit.side ?? "").type(13).lineLimit(1).frame(width: 112, alignment: .leading)
            Text(hit.note ?? "").type(12).monospacedDigit().lineLimit(1).frame(width: 66, alignment: .trailing)
            ZStack { hit.mark }.frame(width: 16)
        }
        .foregroundStyle(Tone.faint)
    }

    @ViewBuilder private var lead: some View {
        switch hit.look {
        case .mark(let mark): mark
        case .icon(let icon): Glyph(icon, 13).foregroundStyle(Tone.muted)
        case .photo(let media, _): Photo(media.path, width: 18, height: 18, words: hit.title).clipShape(RoundedRectangle(cornerRadius: 4))
        case .engine(let ai): EngineDot(ai.dot, side: 7)
        case .project(let name): ProjectMark(name, 13).foregroundStyle(Tone.muted)
        }
    }
}
#endif
