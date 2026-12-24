import PlopData
import PlopDesign
import PlopStore
import SwiftUI

/// 프로젝트 방. 아이폰은 대화가 바탕이고 나머지는 한 겹 들어간다(`RoomPhone`, `RoomSide`).
/// Mac 은 위에서 구획을 고르고, 아래 쓰는 칸은 바로 이 프로젝트에 맡긴다.
public struct RoomView: View {
    #if os(iOS)
    private let side: Place.Part?
    #else
    enum Part: String, CaseIterable {
        case threads, talk, files, know, setup

        var name: String {
            switch self {
            case .threads: say("스레드")
            case .talk: say("대화")
            case .files: say("파일")
            case .know: say("알아 둘 것")
            case .setup: say("설정")
            }
        }
    }

    @State private var part = Part.threads
    @State private var renaming = false
    #endif
    @State private var name: String
    /// 프로젝트 목록이 새것이라, 거기 없으면 정말 없다.
    @State private var isSure = false
    @Environment(Plop.self) private var plop
    @Environment(\.go) private var go

    public init(_ name: String, at part: Place.Part? = nil) {
        _name = State(initialValue: name)
        #if os(iOS)
        side = part
        #else
        _part = State(initialValue: part.flatMap { Part(rawValue: $0.rawValue) } ?? .threads)
        #if DEBUG
        if let part = UserDefaults.standard.string(forKey: "part").flatMap(Part.init) { _part = State(initialValue: part) }
        #endif
        #endif
    }

    public var body: some View {
        face
            .task { await plop.projects.cards.watch() }
            .task { await plop.threads.bench.watch() }
            .task {
                await plop.projects.cards.settle()
                isSure = true
            }
    }

    #if os(iOS)
    @ViewBuilder private var face: some View {
        if isGone { Leaf(sayOne("프로젝트"), .plain) { gone } } else if let side { RoomSide(name: name, part: side, rename: rename) } else { RoomPhone(name: name, rename: rename) }
    }
    #else
    private var face: some View {
        Leaf(isGone ? sayOne("프로젝트") : name, .plain) {
            if isGone {
                gone
            } else {
                content
                    .id(part)
                    .topBar { head }
                    .bottomBar { if part == .threads || part == .talk { bar } }
            }
        } tail: {
            if !isGone {
                BarMenu(.dots, say("더 보기")) {
                    [[MenuItem(say("이 프로젝트에서 만든 것"), .made) { go(.made(in: name)) }]]
                        + ProjectActs(name: name, isPinned: isPinned, plop: plop, go: go, rename: { renaming = true }, gone: { go(.projects) }).groups
                }
            }
        }
    }

    private var isPinned: Bool { plop.projects.cards.value?.first { $0.name == name }?.isPinned ?? false }
    #endif

    /// 지웠거나 이름이 바뀐 프로젝트. 아직 불러오는 중이면 없는 것으로 보지 않는다.
    private var isGone: Bool { isSure && plop.projects.cards.value?.contains { $0.name == name } == false }

    private var gone: some View {
        Blank(say("“\(name)” 프로젝트가 없어요"), .folder, sub: say("지웠거나 이름이 바뀌었을 수 있어요")) {
            GlassButton(say("프로젝트 모두 보기")) { go(.projects) }
        }
    }

    #if os(macOS)
    private var head: some View {
        VStack(spacing: Space.small) {
            if renaming { RenameField(name) { renaming = false } save: { rename($0) } }
            Chooser($part, Part.allCases.map { Choice($0, $0.name) })
        }
        .frame(maxWidth: Extent.home, alignment: .leading)
        .padding(.horizontal, Space.side)
        .padding(.vertical, 6)
    }

    private var bar: some View {
        WriteBar(.room(name), say("이 프로젝트에 맡기거나 물어보세요")) { _ in part = .talk }
    }

    @ViewBuilder private var content: some View {
        switch part {
        case .threads: RoomThreads(name: name) { part = .talk }
        case .talk: RoomTalk(name: name)
        case .files: RoomFiles(name: name) { part = .setup }
        case .know: RoomKnow(name: name)
        case .setup: RoomSetup(name: name) { rename($0) } gone: { go(.projects) }
        }
    }
    #endif

    private func rename(_ new: String) {
        let new = new.trimmingCharacters(in: .whitespacesAndNewlines)
        guard !new.isEmpty, new != name else { return }
        plop.rename(project: name, to: new)
        name = new
    }
}

#if os(macOS)
/// 방의 스레드들. 이름이 파란 것은 앱에서 여기뿐이다.
private struct RoomThreads: View {
    let name: String
    /// 나눠 맡긴 뒤에.
    let sent: () -> Void
    @Environment(Plop.self) private var plop
    @Environment(\.go) private var go
    @State private var hand = Hand()
    @State private var giving = false

    var body: some View {
        Loaded(plop.threads.bench) { _ in
            threads
        } wait: {
            LinesWait()
        }
    }

    private var hasMade: Bool { plop.work.outcomes.contains { $0.project == name && $0.isMade } }

    @ViewBuilder private var threads: some View {
        let board = plop.threads.board
        let rows = board.rooms[name] ?? []
        if giving {
            HandOut(name: name, rows: rows) { isSent in
                withAnimation(Move.small) { giving = false }
                if isSent { sent() }
            }
        } else if rows.isEmpty {
            Blank(say("아직 스레드가 없어요"), .work, sub: say("아래에 할 일을 적으면 이 프로젝트의 스레드가 생겨요"))
                .frame(maxHeight: .infinity, alignment: .top)
        } else {
            Lines {
                HStack(spacing: Space.small) {
                    GlassButton(say("새 스레드"), .write, size: .small) { go(.newThread(project: name)) }
                    GlassButton(say("나눠 맡기기"), .steps, size: .small) { withAnimation(Move.small) { giving = true } }
                    if hasMade { GlassButton(say("만든 것"), .made, size: .small) { go(.made(in: name)) } }
                    Spacer(minLength: 0)
                    if hand.picked != nil { GlassButton(say("마치기"), size: .small) { hand.picked = nil } }
                }
                .padding(.horizontal, Space.tight)
                .padding(.bottom, Space.small)
                ForEach(rows) { ThreadRow($0, hand, names: false, isTwin: board.twins.contains($0.id)) }
            }
            .rowInk(Tone.thread)
            .bottomBar { if let picked = hand.picked { PickBar(picked: picked, hand: hand) } }
            .refreshable { await plop.threads.bench.reload() }
        }
    }
}
#endif

/// 방의 파일. 묶인 폴더가 없으면 묶으러 가게 한다.
struct RoomFiles: View {
    let name: String
    let bind: () -> Void
    @Environment(Plop.self) private var plop

    var body: some View {
        Loaded(plop.projects.bounds(name)) { bounds in
            if bounds.items.isEmpty {
                Blank(say("묶인 폴더가 없어요"), .folder, sub: say("폴더를 묶으면 여기서 파일을 보고 고치고, AI 도 그 폴더에서 일해요")) {
                    GlassButton(say("폴더 묶기"), .plus, .main, action: bind)
                }
                .frame(maxHeight: .infinity, alignment: .top)
            } else {
                FileTree(root: Root.project(name).text)
            }
        }
    }
}
