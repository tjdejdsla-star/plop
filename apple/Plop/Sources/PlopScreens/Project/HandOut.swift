import PlopData
import PlopDesign
import PlopStore
import SwiftUI

/// 여러 스레드에 한꺼번에 나눠 맡기기. 고른 스레드마다 일이 하나씩 생긴다.
struct HandOut: View {
    let name: String
    let rows: [Bench]
    /// 맡겼으면 참, 그만두었으면 거짓.
    let done: (Bool) -> Void
    @Environment(Plop.self) private var plop
    @State private var picked: [Int] = []
    @State private var words: [Int: String] = [:]
    @State private var fresh: [String] = []
    @State private var title = ""
    @State private var text = ""
    @State private var engine: String?
    /// 아이폰에서는 먼저 고르고 나서 적는다. 글자판이 고를 목록을 가리지 않게.
    @State private var typing = Taste.isMac
    @State private var filter = ""

    /// 본체가 한 번에 받는 만큼.
    private static let most = 12
    private var count: Int { picked.count + fresh.count }
    private var isFull: Bool { count >= Self.most }

    var body: some View {
        Lines {
            Hint(say("고른 스레드마다 일을 하나씩 맡겨요. 한 번에 \(Self.most)개까지예요."))
                .padding(.horizontal, Space.medium).padding(.top, pick(0, Space.small)).padding(.bottom, Space.small)
            if rows.count > 6 { Field($filter, say("스레드 찾기"), .search).padding(.horizontal, pick(Space.tight, Space.medium)).padding(.bottom, Space.small) }
            ForEach(shown) { row in line(row) }
            ForEach(fresh, id: \.self) { title in
                Row(title, sub: say("새 스레드"), action: { fresh.removeAll { $0 == title } }) { PickMark(on: true) } tail: { EmptyView() }
            }
            Field($title, say("새 스레드 이름을 적고 더하기"), .plus, done: add).padding(.horizontal, Space.tight).padding(.top, Space.small).disabled(isFull)
        }
        #if os(macOS)
        .rowInk(Tone.thread)
        #endif
        .bottomBar { bar }
        .task { await plop.settings.engines.watch() }
    }

    @ViewBuilder private func line(_ row: Bench) -> some View {
        let isPicked = picked.contains(row.id)
        #if os(macOS)
        Row(row.title, sub: row.line, chosen: isPicked, action: { toggle(row.id) }) { PickMark(on: isPicked) } tail: { row.phase.mark.sign }
        #else
        Row(row.title, action: { toggle(row.id) }) { PickMark(on: isPicked) } tail: {
            if let ai = row.worker?.ai {
                HStack(spacing: 5) {
                    EngineDot(ai.dot, side: 6)
                    Text(ai.name).type(.tag, .regular).foregroundStyle(Tone.faint).lineLimit(1)
                }
                .frame(maxWidth: 86, alignment: .trailing)
            }
            row.phase.mark.sign
        }
        .accessibilityAddTraits(isPicked ? .isSelected : [])
        #endif
        if isPicked {
            Field(own(row.id), say("이 스레드에만 할 말"))
                .padding(.leading, Space.huge).padding(.trailing, Space.tight).padding(.vertical, Space.tight)
        }
    }

    private var shown: [Bench] {
        guard let sift = Sift(filter) else { return rows }
        return rows.filter { picked.contains($0.id) || sift.finds(Sift.Hay($0.title)) }
    }

    private var bar: some View {
        Composer {
            EnginePick(engine: $engine)
        } field: {
            Editor($text, say("모두에게 할 말"), focus: $typing, send: send)
        } tail: {
            GlassButton(.close, say("그만두기")) { done(false) }
            GlassButton(.send, say("\(count)개에 맡기기"), .main, action: send).disabled(!isReady)
        }
    }

    private var isReady: Bool { count > 0 && !text.trimmingCharacters(in: .whitespacesAndNewlines).isEmpty }

    private func own(_ id: Int) -> Binding<String> { Binding { words[id] ?? "" } set: { words[id] = $0.isEmpty ? nil : $0 } }

    private func toggle(_ id: Int) {
        if let i = picked.firstIndex(of: id) { picked.remove(at: i) } else if !isFull { picked.append(id) }
    }

    private func add() {
        let new = title.trimmingCharacters(in: .whitespacesAndNewlines)
        guard !new.isEmpty, !isFull, !fresh.contains(new) else { return }
        fresh.append(String(new.prefix(40)))
        title = ""
    }

    private func send() {
        guard isReady else { return }
        let targets = picked.map { API.Target(thread: $0, words: words[$0]) } + fresh.map { API.Target(title: $0) }
        plop.assign(project: name, text.trimmingCharacters(in: .whitespacesAndNewlines), to: targets, engine: engine)
        done(true)
    }
}

/// 누구에게 맡길지. 고르지 않으면 plop 이 알아서 고른다.
struct EnginePick: View {
    @Binding var engine: String?
    @Environment(Plop.self) private var plop
    @State private var open = false

    var body: some View {
        let all = plop.settings.engines.value?.all.filter(\.canWork) ?? []
        Button { open.toggle() } label: {
            EngineDot(engine.map { PlopDesign.Engine($0) } ?? .auto, side: 10).frame(width: Extent.touch, height: Extent.touch).contentShape(Rectangle())
        }
        .buttonStyle(.plain)
        .accessibilityLabel(say("맡을 AI"))
        .popup($open) {
            MenuList(
                [MenuItem(say("알아서"), sub: say("일에 맞는 AI 를 plop 이 골라요"), chosen: engine == nil) { engine = nil }],
                all.map { one in MenuItem(one.name, chosen: engine == one.id) { engine = one.id } })
        }
    }
}
