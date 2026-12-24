import PlopData
import PlopDesign
import PlopScreens
import PlopStore
import SwiftUI

/// 하던 일 위의 한 줄: 프로젝트 대화, 그 프로젝트에서 열어 둔 스레드, 새 스레드, 오른쪽에 "…".
struct TabStrip: View {
    let studio: Studio
    /// 이 칸의 너비. 좁으면 글자와 탭이 함께 작아진다.
    let width: CGFloat
    @Environment(Plop.self) private var plop
    @Environment(\.apart) private var apart
    @State private var faces: [TabFace] = []
    @State private var sides: [Int: CGFloat] = [:]
    @State private var held: Held?

    /// 끌고 있는 탭.
    private struct Held: Equatable {
        let id: Int
        let from: CGFloat
        var moved: CGFloat = 0
    }

    private struct Seen: Equatable {
        let tabs: [Tabs.Tab]
        let rows: [Bench]?
        let now: Place?
    }

    var body: some View {
        let project = studio.project(plop)
        HStack(spacing: 3) {
            strip(project)
            if let id = studio.thread {
                ThreadDots(id, more: more(project))
            } else if let project {
                RoomDots(project, more: more(nil))
            }
        }
        .padding(.horizontal, 10)
        .deskHead()
        .onChange(of: Seen(tabs: studio.tabs.all, rows: plop.threads.bench.value, now: studio.scene.main), initial: true) {
            faces = TabFace.all(studio, plop)
            seed(project)
        }
    }

    private func strip(_ project: String?) -> some View {
        ScrollViewReader { scroll in
            ScrollView(.horizontal) {
                HStack(spacing: Self.gap) {
                    Button { if let project { studio.go(.room(project)) } else { studio.openAll() } } label: {
                        HStack(spacing: 6) {
                            Glyph(.talk, 12.5)
                            Text(project == nil ? say("작업실") : say("프로젝트 대화")).type(12.5, .semibold).lineLimit(1)
                        }
                        .padding(.horizontal, 11)
                        .frame(height: 31)
                    }
                    .buttonStyle(DeskStyle(chosen: studio.room != nil))
                    .id(0)
                    ForEach(faces) { tab($0, project) }
                    DeskButton(.plus, say("새 스레드"), size: 13, side: 27, keys: Deed.newThread.sign) { studio.go(.newThread(project: project)) }
                }
                .animation(Move.small, value: faces.map(\.id))
            }
            .scrollIndicators(.hidden)
            // 자리가 잡힌 뒤에 옮긴다. 그 전에 옮기면 좁은 창에서 고른 탭이 잘린다
            .task(id: [studio.thread ?? 0, Int(width), faces.count]) {
                try? await Task.sleep(for: .milliseconds(80))
                guard !Task.isCancelled else { return }
                withAnimation(Move.small) { scroll.scrollTo(studio.thread ?? 0) }
            }
        }
    }

    private func tab(_ face: TabFace, _ project: String?) -> some View {
        TabButton(face: face, isOn: face.id == studio.thread, isTight: width < 630, open: { studio.go(.thread(face.id)) }, close: { studio.close(tab: face.id, room: project) })
            .onGeometryChange(for: CGFloat.self) { $0.size.width } action: { sides[face.id] = $0 }
            .contextMenu { MenuLines(TabMenu(tab: face.tab, studio: studio, room: project, apart: apart, near: faces.map(\.id)).groups) }
            .offset(x: held?.id == face.id ? shift : 0)
            .zIndex(held?.id == face.id ? 1 : 0)
            .highPriorityGesture(drag(face))
            .id(face.id)
    }

    /// 스레드의 "…" 뒤에 이어 놓는 것: 그 프로젝트의 것과 창 전체의 것.
    private func more(_ project: String?) -> [[MenuItem]] {
        let room = project.map { name in
            [
                MenuItem(say("프로젝트 대화 열기"), .talk) { studio.go(.room(name)) },
                MenuItem(say("새 스레드"), .plus) { studio.go(.newThread(project: name)) },
                MenuItem(say("스레드에 나눠 맡기기"), .steps) { studio.go(.room(name)); studio.roomPart = .hand },
                MenuItem(say("프로젝트 메모"), .memo) { studio.go(.room(name)); studio.roomPart = .know },
                MenuItem(say("프로젝트 관리"), .folder) { studio.go(.room(name)); studio.roomPart = .setup },
            ]
        }
        return [
            room ?? [],
            [
                MenuItem(say("모든 스레드 보기"), .work) { studio.openAll() },
                MenuItem(say("작업 기록"), .history) { studio.go(.record) },
                MenuItem(say("단축키와 상태 안내"), .info) { studio.over = .keys },
            ],
        ].filter { !$0.isEmpty }
    }

    /// 프로젝트를 처음 열면 맨 앞의 스레드 셋을 탭으로 펴 둔다.
    private func seed(_ project: String?) {
        guard let project, let rows = plop.threads.board.rooms[project], !rows.isEmpty else { return }
        if studio.tabs.seed(project, faces.allSatisfy { $0.id == studio.thread } ? rows.prefix(3).map(\.id) : [], before: studio.thread) { faces = TabFace.all(studio, plop) }
    }

    // MARK: 끌어 옮기기

    private static let gap: CGFloat = 2

    private func drag(_ face: TabFace) -> some Gesture {
        DragGesture(minimumDistance: 6, coordinateSpace: .global)
            .onChanged { move(face, $0.translation.width) }
            .onEnded { _ in
                withAnimation(Move.small) { held = nil }
                studio.keep()
            }
    }

    private func left(_ id: Int) -> CGFloat { faces.prefix { $0.id != id }.reduce(0) { $0 + (sides[$1.id] ?? 0) + Self.gap } }

    private func move(_ face: TabFace, _ moved: CGFloat) {
        guard let now = faces.firstIndex(where: { $0.id == face.id }) else { return }
        var new = held ?? Held(id: face.id, from: left(face.id))
        new.moved = moved
        held = new
        // 끌고 있는 탭의 가운데가 들어선 자리
        let middle = new.from + moved + (sides[face.id] ?? 0) / 2
        let to = faces.lastIndex { left($0.id) <= middle } ?? 0
        // 다른 프로젝트의 탭도 사이에 있을 수 있어, 그 자리에 있던 탭의 자리로 옮긴다
        if to != now, let place = studio.tabs.all.firstIndex(where: { $0.id == faces[to].id }) { studio.tabs.move(face.id, to: place) }
    }

    /// 자리를 옮긴 만큼을 빼야 손끝에 그대로 붙어 있다.
    private var shift: CGFloat { held.map { $0.from + $0.moved - left($0.id) } ?? 0 }
}

/// 탭 하나에 보일 것.
struct TabFace: Identifiable, Equatable {
    let tab: Tabs.Tab
    let title: String
    let phase: Bench.Phase
    let ai: AI?
    var id: Int { tab.id }

    /// 보고 있는 프로젝트의 것만. 지웠거나 보관한 스레드의 탭은 숨기고, 되돌리면 다시 보인다.
    static func all(_ studio: Studio, _ plop: Plop) -> [TabFace] {
        let project = studio.project(plop), now = studio.thread
        let known = Dictionary((plop.threads.bench.value ?? []).map { ($0.id, $0) }) { first, _ in first }
        return studio.tabs.all.compactMap { tab in
            let row = known[tab.id]
            guard tab.id == now || row != nil && row?.project == project else { return nil }
            return TabFace(tab: tab, title: row?.title ?? plop.threads.open(tab.id).chat?.title ?? "", phase: row?.phase ?? .done, ai: row?.worker?.ai)
        }
    }
}

private struct TabButton: View {
    let face: TabFace
    let isOn: Bool
    let isTight: Bool
    let open: () -> Void
    let close: () -> Void
    @State private var isOver = false

    var body: some View {
        Button(action: open) {
            HStack(spacing: 7) {
                ThreadDot(ai: face.ai)
                Text(face.title).type(isTight ? 12 : 13, isOn ? .semibold : .medium).lineLimit(1).frame(maxWidth: isTight ? 109 : 162)
                if face.tab.isPinned { Glyph(.pin, 9, .medium) }
            }
            .padding(.horizontal, isTight ? 7 : 10)
            .frame(height: 31)
        }
        .buttonStyle(DeskStyle(chosen: isOn))
        .accessibilityLabel("\(face.title), \(face.phase.name)")
        .accessibilityAddTraits(isOn ? .isSelected : [])
        .overlay(alignment: .trailing) { if isOver, !face.tab.isPinned { shut } }
        .onHover { isOver = $0 }
        .help(face.title)
    }

    private var shut: some View {
        Button(action: close) {
            Glyph(.close, 10).foregroundStyle(Tone.muted).frame(width: 20, height: 22)
                .background(Tone.fill, in: RoundedRectangle(cornerRadius: 6, style: .continuous))
                .contentShape(Rectangle())
        }
        .buttonStyle(.plain)
        .padding(.trailing, 2)
        .accessibilityLabel(say("“\(face.title)” 탭 닫기"))
        .tip(say("탭 닫기"), isOn ? Deed.closeTab.sign : nil)
    }
}

/// 탭의 오른쪽 누르기 메뉴.
private struct TabMenu {
    let tab: Tabs.Tab
    let studio: Studio
    let room: String?
    let apart: Go?
    /// 지금 보이는 탭들. 다른 프로젝트의 탭은 건드리지 않는다.
    let near: [Int]

    var groups: [[MenuItem]] {
        let tabs = studio.tabs
        let after = Array(near.drop { $0 != tab.id }.dropFirst())
        let others = near.filter { $0 != tab.id }
        return [
            [
                MenuItem(tab.isPinned ? say("탭 고정 풀기") : say("탭 고정"), tab.isPinned ? .unpin : .pin) {
                    tabs.pin(tab.id, !tab.isPinned)
                    studio.keep()
                }
            ] + (apart.map { apart in [MenuItem(say("새 창에서 열기"), .open) { apart(.thread(tab.id)) }] } ?? []),
            [
                MenuItem(say("탭 닫기"), .close) { studio.close(tab: tab.id, room: room) },
                MenuItem(say("다른 탭 닫기"), .none) { studio.close(others, keeping: tab.id) },
            ] + (after.isEmpty ? [] : [MenuItem(say("오른쪽 탭 닫기"), .none) { studio.close(after, keeping: tab.id) }]),
        ]
    }
}
