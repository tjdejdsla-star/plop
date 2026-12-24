#if os(macOS)
import PlopData
import PlopDesign
import PlopStore
import SwiftUI

/// Mac 의 방에서 펴 둔 갈래. 대화가 바탕이고 나머지는 "…" 메뉴에서 연다.
public enum RoomPart: Sendable {
    case talk, files, know, setup

    /// 밖에서 갈래까지 짚어 연 방.
    public init(_ part: Place.Part) {
        self = switch part {
        case .threads, .hand, .fresh, .note: .talk
        case .files: .files
        case .know: .know
        case .setup: .setup
        }
    }
}

public extension EnvironmentValues {
    @Entry var roomPart: Binding<RoomPart> = .constant(.talk)
    /// 새 프로젝트 창을 연다.
    @Entry var newProject: () -> Void = {}
}

/// 방의 "…". 탭 줄에 놓인다.
public struct RoomDots: View {
    private let name: String
    private let more: [[MenuItem]]
    @Environment(Plop.self) private var plop
    @Environment(\.go) private var go
    @Environment(\.sure) private var sure
    @Environment(\.roomPart) private var part

    public init(_ name: String, more: [[MenuItem]] = []) {
        self.name = name
        self.more = more
    }

    public var body: some View {
        BareMenu(.dots, say("대화 메뉴")) {
            MenuLines([
                [
                    MenuItem(say("프로젝트 대화 열기"), .talk, chosen: part.wrappedValue == .talk) { part.wrappedValue = .talk },
                    MenuItem(say("새 스레드"), .write) { go(.room(name, .fresh)) },
                    MenuItem(say("스레드에 나눠 맡기기"), .branch) { go(.room(name, .hand)) },
                    MenuItem(say("프로젝트 메모"), .memo) { go(.room(name, .note)) },
                    MenuItem(say("프로젝트 관리"), .manage, chosen: part.wrappedValue == .setup) { part.wrappedValue = .setup },
                ],
                [
                    MenuItem(say("파일"), .folder, chosen: part.wrappedValue == .files) { part.wrappedValue = .files },
                    MenuItem(say("기억"), .plain, chosen: part.wrappedValue == .know) { part.wrappedValue = .know },
                    MenuItem(say("이 프로젝트에서 만든 것"), .made) { go(.made(in: name)) },
                ],
            ] + acts.groups + more)
        }
    }

    private var acts: ProjectActs {
        ProjectActs(name: name, isPinned: isPinned, plop: plop, go: go, sure: sure, renamed: { go(.room($0)) }, gone: { go(.projects) }, hasStart: true)
    }

    private var isPinned: Bool { plop.projects.cards.value?.first { $0.name == name }?.isPinned ?? false }
}

/// 프로젝트의 방: 그 프로젝트에서 나눈 말과 나눠 맡긴 일.
struct RoomDesk: View {
    let name: String
    let isGone: Bool
    @State private var pairs: [RoomPair] = []
    /// 받은 것 모두. 새로 받은 쪽에서 앞이 밀려나도 읽던 글은 그 자리에 있다.
    @State private var items: [Room] = []
    @State private var hasMore: Bool?
    @State private var place = ScrollPosition(idType: String.self)
    @Environment(Plop.self) private var plop
    @Environment(\.go) private var go
    @Environment(\.roomPart) private var part
    @Environment(\.beside) private var beside

    var body: some View {
        if isGone {
            Blank(say("“\(name)” 프로젝트가 없어요"), .folder, sub: say("지웠거나 이름이 바뀌었을 수 있어요")) {
                GlassButton(say("프로젝트 모두 보기")) { go(.projects) }
            }
            .frame(maxHeight: .infinity)
        } else if part.wrappedValue == .talk {
            talk
        } else {
            VStack(spacing: 0) {
                DeskBack(title: title) { part.wrappedValue = .talk }
                page.frame(maxHeight: .infinity)
            }
        }
    }

    private var title: String {
        switch part.wrappedValue {
        case .talk: name
        case .files: say("파일")
        case .know: say("기억")
        case .setup: say("프로젝트 관리")
        }
    }

    @ViewBuilder private var page: some View {
        switch part.wrappedValue {
        case .talk: EmptyView()
        case .files: RoomFiles(name: name) { part.wrappedValue = .setup }
        case .know: RoomKnow(name: name)
        case .setup: RoomSetup(name: name) { go(.room($0)) } gone: { go(.projects) }
        }
    }

    private var rows: [Bench] { plop.threads.board.rooms[name] ?? [] }

    // MARK: 대화

    private var talk: some View {
        let shelf = plop.projects.room(name), sending = plop.projects.sending[name] ?? []
        let turns = plop.work.turns.filter { $0.project == name }
        return DeskTalk(
            .room(name), turn: turns.first { $0.thread != nil && $0.thread == beside } ?? turns.first, turns: turns.count,
            last: sending.last?.id ?? pairs.last?.id, isLong: false, place: $place
        ) {
            DeskName(name) {
                DeskCounts(rows: rows)
            } tail: {
                DeskWord(.memo, say("프로젝트 메모")) { go(.room(name, .note)) }
            }
            if hasMore ?? shelf.value?.hasMore ?? false {
                Button(say("이전 내용 보기"), action: more).buttonStyle(DimStyle()).type(12.5).foregroundStyle(Tone.muted)
            }
            if let fault = shelf.fault, shelf.value == nil {
                Blank(fault.line, .retry) { GlassButton(say("다시 해 보기"), .retry) { shelf.refresh() } }
            } else if shelf.value == nil {
                PlopDesign.Mark.running
            } else if pairs.isEmpty, sending.isEmpty {
                empty
            }
            // 그릴 것이 없는 줄도 자리를 재면 사이가 벌어진다
            ForEach(pairs.filter { $0.isShown(over: turns) }) { RoomDeskLine(pair: $0, name: name).marksSpot($0.id) }
            ForEach(sending) { RoomSending(sending: $0) }
        }
        .task(id: name) { await shelf.watch() }
        .onChange(of: shelf.value?.items, initial: true) { lay(items.joined(shelf.value?.items ?? [])) }
    }

    @ViewBuilder private var empty: some View {
        if rows.isEmpty {
            DeskPill(say("새 스레드"), isMain: true) { go(.room(name, .fresh)) }
        } else {
            WorkRows(rows: Array(rows.prefix(12)).map { WorkRows.Work($0) })
        }
    }

    private func lay(_ new: [Room]) {
        items = new
        pairs = RoomPair.all(new)
    }

    private func more() {
        guard let first = items.first?.at else { return }
        Task {
            guard let page = await plop.projects.older(name, than: first) else { return }
            lay(page.items.joined(items))
            hasMore = page.hasMore && !page.items.isEmpty
        }
    }
}

/// 방의 다른 갈래 위에 놓이는 줄. 대화로 돌아간다.
private struct DeskBack: View {
    let title: String
    let back: () -> Void

    var body: some View {
        HStack(spacing: 6) {
            DeskButton(.back, say("프로젝트 대화"), size: 12, side: 27, action: back)
            Text(title).type(14, .semibold).foregroundStyle(Tone.strong)
        }
        .padding(.horizontal, 12)
        .deskHead(40)
    }
}

/// 이름 아래의 상태 개수. 없는 상태는 적지 않는다.
struct DeskCounts: View {
    let rows: [Bench]

    var body: some View {
        HStack(spacing: 13) {
            cell(.mine, say("내 차례"))
            cell(.working, say("하는 중"))
            cell(.fresh, say("새 결과"))
            cell(.waiting, say("기다리는 중"))
        }
        .type(12, .medium)
        .foregroundStyle(Tone.muted)
    }

    @ViewBuilder private func cell(_ phase: Bench.Phase, _ words: String) -> some View {
        let count = rows.count { $0.phase == phase }
        if count > 0 {
            HStack(spacing: 6) {
                phase.treeMark.frame(width: 12)
                Text("\(count)").monospacedDigit()
            }
            .accessibilityElement(children: .ignore)
            .accessibilityLabel(say("\(words) \(count)개"))
            .help(say("\(words) \(count)개"))
        }
    }
}

/// 맡긴 말 하나와 거기서 온 결과들. 다음 말을 하기 전까지 온 것을 그 말에 붙인다.
struct RoomPair: Identifiable, Equatable {
    let item: Room
    var done: [Done] = []
    var id: String { item.id }

    struct Done: Identifiable, Equatable {
        let id: String
        let line: Int
        let title: String
        let job: Int?
        let text: String
    }

    /// 아직 답하지 않은 물음은 쓰는 칸 위의 카드로 떠 있다.
    func isShown(over turns: [Turn]) -> Bool {
        switch item {
        case .ask(_, let line, _, let isOpen, _, _): isOpen && !turns.contains { $0.thread == line.id }
        case .done: !done.isEmpty
        case .started, .step: false
        default: true
        }
    }

    /// 시작했다는 것과 걸음은 대화에 적지 않는다. 나눠 맡긴 카드의 표시로 보인다.
    static func all(_ items: [Room]) -> [RoomPair] {
        var out: [RoomPair] = []
        /// 결과가 아직 오지 않은 스레드마다 그것을 맡긴 자리.
        var open: [Int: Int] = [:]
        for item in items {
            switch item {
            case .started, .step: continue
            case .said:
                open = [:]
                out.append(RoomPair(item: item))
            case .sent(_, let lines, _, _, _):
                for line in lines { open[line.id] = out.count }
                out.append(RoomPair(item: item))
            case .done(let id, let line, let job, let text, _, _, _):
                let new = Done(id: id, line: line.id, title: line.title, job: job, text: text)
                if let at = open.removeValue(forKey: line.id) { out[at].done.append(new) } else { out.append(RoomPair(item: item, done: [new])) }
            default: out.append(RoomPair(item: item))
            }
        }
        return out
    }
}
#endif
