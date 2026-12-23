import PlopData
import PlopDesign
import PlopScreens
import PlopStore
import SwiftUI

/// 열어 둔 스레드의 탭 줄. 둘 이상이거나 고정한 것이 있을 때만 있다.
struct TabStrip: View {
    let studio: Studio
    @Environment(Plop.self) private var plop
    @State private var faces: [TabFace] = []
    @State private var width: CGFloat = 0
    @State private var held: Held?

    /// 끌고 있는 탭.
    private struct Held: Equatable {
        let id: Int
        let from: Int
        var moved: CGFloat = 0
    }

    private struct Seen: Equatable {
        let tabs: [Tabs.Tab]
        let rows: [Bench]?
        let now: Int?
    }

    var body: some View {
        let seen = Seen(tabs: studio.tabs.all, rows: plop.threads.bench.value, now: studio.thread)
        ZStack {
            if faces.count > 1 || faces.first?.tab.isPinned == true { strip }
        }
        .frame(maxWidth: .infinity)
        .onGeometryChange(for: CGFloat.self) { $0.size.width } action: { width = $0 }
        .onChange(of: seen, initial: true) { faces = TabFace.all(seen.tabs, seen.rows, now: seen.now, plop) }
    }

    private var strip: some View {
        ScrollViewReader { scroll in
            ScrollView(.horizontal) {
                HStack(spacing: Self.gap) {
                    ForEach(faces) { face in
                        TabButton(face: face, isOn: face.id == studio.thread, open: { studio.go(.thread(face.id)) }, close: { studio.close(tab: face.id) })
                            .frame(width: side)
                            .heldMenu { TabMenu(tab: face.tab, studio: studio, apart: apart).groups }
                            .offset(x: held?.id == face.id ? shift : 0)
                            .zIndex(held?.id == face.id ? 1 : 0)
                            .highPriorityGesture(drag(face))
                    }
                }
                .animation(Move.small, value: faces.map(\.id))
            }
            .scrollIndicators(.hidden)
            .onChange(of: studio.thread, initial: true) { if let id = studio.thread { scroll.scrollTo(id) } }
        }
        .padding(.bottom, 6)
    }

    @Environment(\.apart) private var apart

    private static let gap: CGFloat = 3
    private var side: CGFloat {
        let count = CGFloat(max(faces.count, 1))
        return min(210, max(92, (width - Self.gap * (count - 1)) / count))
    }

    // MARK: 끌어 옮기기

    private func drag(_ face: TabFace) -> some Gesture {
        DragGesture(minimumDistance: 6, coordinateSpace: .global)
            .onChanged { move(face, $0.translation.width) }
            .onEnded { _ in
                withAnimation(Move.small) { held = nil }
                studio.keep()
            }
    }

    private func move(_ face: TabFace, _ moved: CGFloat) {
        guard let now = faces.firstIndex(where: { $0.id == face.id }) else { return }
        var new = held ?? Held(id: face.id, from: now)
        new.moved = moved
        held = new
        let to = min(max(new.from + Int((moved / (side + Self.gap)).rounded()), 0), faces.count - 1)
        // 목록에 없어 안 보이는 탭도 사이에 있을 수 있어, 그 자리에 있던 탭의 자리로 옮긴다
        if to != now, let place = studio.tabs.all.firstIndex(where: { $0.id == faces[to].id }) { studio.tabs.move(face.id, to: place) }
    }

    /// 자리를 옮긴 만큼을 빼야 손끝에 그대로 붙어 있다.
    private var shift: CGFloat {
        guard let held, let now = faces.firstIndex(where: { $0.id == held.id }) else { return 0 }
        return held.moved - CGFloat(now - held.from) * (side + Self.gap)
    }
}

/// 탭 하나에 보일 것.
struct TabFace: Identifiable, Equatable {
    let tab: Tabs.Tab
    let title: String
    let phase: Bench.Phase
    let ai: AI?
    var id: Int { tab.id }

    /// 지웠거나 보관한 스레드의 탭은 숨긴다. 되돌리면 다시 보인다.
    static func all(_ tabs: [Tabs.Tab], _ rows: [Bench]?, now: Int?, _ plop: Plop) -> [TabFace] {
        let known = Dictionary((rows ?? []).map { ($0.id, $0) }) { first, _ in first }
        return tabs.compactMap { tab in
            let row = known[tab.id]
            guard row != nil || tab.id == now else { return nil }
            return TabFace(tab: tab, title: row?.title ?? plop.threads.open(tab.id).chat?.title ?? "", phase: row?.phase ?? .done, ai: row?.worker?.ai)
        }
    }
}

private struct TabButton: View {
    let face: TabFace
    let isOn: Bool
    let open: () -> Void
    let close: () -> Void
    @State private var isOver = false

    var body: some View {
        Button(action: open) {
            HStack(spacing: 5) {
                lead.frame(width: 16, height: 16)
                Text(face.title).type(.sub, isOn ? .semibold : .regular).lineLimit(1).truncationMode(.tail)
                Spacer(minLength: 0)
            }
            .foregroundStyle(isOn ? Tone.strong : Tone.muted)
            .padding(.leading, 8)
            .padding(.trailing, face.tab.isPinned ? 8 : 26)
            .frame(height: 30)
            .background(isOn ? Tone.page : isOver ? Tone.hover : .clear, in: shape)
            .overlay { if isOn { shape.strokeBorder(Tone.line, lineWidth: 0.5) } }
            .contentShape(Rectangle())
        }
        .buttonStyle(.plain)
        .accessibilityLabel("\(face.title), \(face.phase.name)")
        .accessibilityAddTraits(isOn ? .isSelected : [])
        .overlay(alignment: .trailing) { if !face.tab.isPinned { shut } }
        .onHover { isOver = $0 }
        .help(face.title)
    }

    private var shape: RoundedRectangle { RoundedRectangle(cornerRadius: 10, style: .continuous) }

    @ViewBuilder private var lead: some View {
        switch face.phase {
        case .mine: PlopDesign.Mark.turn
        case .working: PlopDesign.Mark.running
        case .fresh where !isOn: PlopDesign.Mark.fresh
        default:
            if face.tab.isPinned { Glyph(.pin, 10, .medium) } else if let ai = face.ai { EngineDot(ai.dot, side: 7) } else { Glyph(.talk, 11) }
        }
    }

    private var shut: some View {
        Button(action: close) {
            Glyph(.close, 8, .bold).foregroundStyle(Tone.muted).frame(width: 26, height: 30).contentShape(Rectangle())
        }
        .buttonStyle(.plain)
        .opacity(isOver || isOn ? 1 : 0)
        .accessibilityLabel(say("“\(face.title)” 탭 닫기"))
        .tip(say("탭 닫기"), isOn ? Deed.closeTab.sign : nil)
    }
}

/// 탭의 오른쪽 누르기 메뉴.
private struct TabMenu {
    let tab: Tabs.Tab
    let studio: Studio
    let apart: Go?

    var groups: [[MenuItem]] {
        let tabs = studio.tabs
        let after = tabs.all.drop { $0.id != tab.id }.dropFirst().map(\.id)
        let others = tabs.all.map(\.id).filter { $0 != tab.id }
        return [
            [
                MenuItem(tab.isPinned ? say("탭 고정 풀기") : say("탭 고정"), tab.isPinned ? .unpin : .pin) {
                    tabs.pin(tab.id, !tab.isPinned)
                    studio.keep()
                }
            ] + (apart.map { apart in [MenuItem(say("새 창에서 열기"), .open) { apart(.thread(tab.id)) }] } ?? []),
            [
                MenuItem(say("탭 닫기"), .close) { studio.close(tab: tab.id) },
                MenuItem(say("다른 탭 닫기"), .none) { studio.close(others, keeping: tab.id) },
            ] + (after.isEmpty ? [] : [MenuItem(say("오른쪽 탭 닫기"), .none) { studio.close(after, keeping: tab.id) }]),
        ]
    }
}
