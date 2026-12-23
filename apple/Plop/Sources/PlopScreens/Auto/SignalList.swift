import PlopData
import PlopDesign
import PlopStore
import SwiftUI

/// 밖에서 생긴 일을 지켜보는 자리: 어디를 볼지, 서버와 사이트, 믿는 곳, 다른 앱의 알림, 요즘 온 것.
struct SignalList: View {
    @Environment(Plop.self) private var plop

    var body: some View {
        Column(width: Extent.reading, gap: Space.group) {
            SettingLoaded(plop.auto.signals) { page in
                SourceGroup(sources: page.sources.filter { !$0.isEmpty })
                WatchGroup(watched: page.watched, found: page.found)
                TrustGroup(sources: page.sources.filter(\.isOn), trusted: page.trusted)
                #if os(macOS)
                // 이 컴퓨터 안에서만 통하는 주소라 폰에서는 쓸 데가 없다
                if let hook = page.sources.first(where: { $0.door != nil }), let door = hook.door, hook.isOn { DoorGroup(door: door) }
                #endif
                RangGroup(rangs: page.recent, names: Dictionary(page.sources.map { ($0.id, $0.short) }) { first, _ in first })
            }
        }
    }
}

// MARK: 어디를 볼지

private struct SourceGroup: View {
    let sources: [Signal]
    @Environment(Plop.self) private var plop

    var body: some View {
        SettingGroup(say("알려 줄 일")) {
            ForEach(sources) { source in
                LongRow(source.name, source.isOn && source.error != nil ? say("연결을 확인해 주세요") : source.about) {
                    HStack(spacing: Space.small) {
                        if source.isOn { RowMenu(say("\(source.short) 어떻게 할지")) { moves(source) } }
                        Knob(source.name, Binding { source.isOn } set: { plop.set(signal: source.id, on: $0) })
                    }
                }
            }
        }
    }

    private func moves(_ source: Signal) -> [[MenuItem]] {
        [[
            MenuItem(say("먼저 물어보기"), chosen: source.move == .ask) { plop.set(signal: source.id, move: .ask) },
            MenuItem(say("묻지 않고 바로 맡기기"), chosen: source.move == .run) { plop.set(signal: source.id, move: .run) },
        ]]
    }
}

/// 줄 끝의 더 보기 단추.
struct RowMenu: View {
    private let words: String
    private let groups: () -> [[MenuItem]]
    @State private var isOpen = false

    init(_ words: String, _ groups: @escaping () -> [[MenuItem]]) {
        self.words = words
        self.groups = groups
    }

    var body: some View {
        Button { isOpen.toggle() } label: {
            Glyph(.dots, 14, .medium)
                .foregroundStyle(isOpen ? Tone.strong : Tone.muted)
                .frame(width: Extent.touch, height: Extent.touch)
                .contentShape(Rectangle())
        }
        .buttonStyle(DimStyle())
        .accessibilityLabel(words)
        .popup($isOpen) { MenuList(groups()) }
    }
}

// MARK: 서버와 사이트

private struct WatchGroup: View {
    let watched: [Watched]
    let found: [Program]
    @Environment(Plop.self) private var plop
    /// 알아듣지 못했을 때 본체가 해 준 말.
    @State private var problem: String?

    var body: some View {
        SettingGroup(say("서버와 사이트"), hint: problem ?? say("1분 넘게 응답이 없으면 알려 줘요")) {
            ForEach(watched) { row($0) }
            ForEach(found) { program in
                LongRow(program.name, say("이 컴퓨터에서 돌고 있어요")) {
                    GlassButton(say("지켜보기"), size: .small) { plop.watch(program) }
                }
            }
            AddLine(say("주소나 “블로그 멈추면 알려 줘”"), trying: add)
        }
    }

    private func row(_ it: Watched) -> some View {
        LongRow(it.name, [it.isDown ? say("응답이 없어요") : nil, it.url].compactMap(\.self).joined(separator: " · ").nilIfEmpty) {
            RowMenu(say("\(it.name) 더 보기")) {
                [
                    [
                        MenuItem(say("알리기만 하기"), chosen: it.move == .tell) { plop.set(watched: it.id, asks: false) },
                        MenuItem(say("고칠지 물어보기"), chosen: it.move != .tell) { plop.set(watched: it.id, asks: true) },
                    ],
                    [MenuItem(say("그만 지켜보기"), .trash) { plop.unwatch(it.id) }],
                ]
            }
        }
    }

    /// 주소만 적었으면 그대로 더하고, 말이면 본체가 읽는다.
    private func add(_ words: String) async -> Bool {
        problem = nil
        guard words.contains(" ") || !words.hasPrefix("http") else {
            plop.watch(url: words)
            return true
        }
        guard let answer = await plop.watch(words: words) else { return false }
        if !answer.isClear { problem = answer.line }
        return answer.isClear
    }
}

private extension String {
    var nilIfEmpty: String? { isEmpty ? nil : self }
}

// MARK: 믿는 곳

/// 처음 보는 곳에서 온 것은 늘 먼저 묻는다. 여기 적힌 곳만 바로 맡긴다.
private struct TrustGroup: View {
    let sources: [Signal]
    let trusted: [String: [String]]
    @Environment(Plop.self) private var plop

    var body: some View {
        // 서버와 달력은 내 것이라 처음부터 모두 믿는다. 고를 것이 있는 곳만 보인다
        let open = sources.filter { trusted[$0.id] != nil && $0.id != "server" && $0.id != "calendar" }
        if !open.isEmpty {
            SettingGroup(say("믿는 곳"), hint: say("처음 보는 곳에서 온 것은 바로 맡기지 않고 먼저 물어봐요")) {
                ForEach(open) { source in
                    let names = trusted[source.id] ?? []
                    SwitchRow(say("\(source.short) 모두 믿기"), Binding { names.contains("*") } set: { plop.trust("*", in: source.id, $0) })
                    if !names.contains("*") {
                        ForEach(names, id: \.self) { name in
                            Row(name, sub: source.short) { EmptyView() } tail: {
                                GlassButton(.close, say("\(name) 빼기"), size: .small) { plop.trust(name, in: source.id, false) }
                            }
                        }
                        AddLine(source.id == "mail" ? say("믿을 메일 주소") : say("믿을 이름")) { plop.trust($0, in: source.id, true) }
                    }
                }
            }
        }
    }
}

// MARK: 다른 앱의 알림

/// 다른 앱이나 서비스가 알릴 주소와 열쇠.
private struct DoorGroup: View {
    let door: Signal.Door
    @Environment(Plop.self) private var plop
    @State private var key: String?

    var body: some View {
        SettingGroup(say("다른 앱이 알릴 주소"), hint: door.hasKey || key != nil ? say("열쇠는 \(door.header) 머리말에 적어요") : say("열쇠를 만들어 다른 앱에 적어 두면 그 앱의 일을 plop 이 받아요")) {
            LongRow(door.url, nil) { copier(door.url, say("주소 복사")) }
            if let key { LongRow(key, say("다시 볼 수 없으니 지금 옮겨 적어 두세요")) { copier(key, say("열쇠 복사")) } }
            LongRow(say("열쇠"), door.hasKey ? say("만들어 둔 것이 있어요") : say("아직 없어요")) {
                GlassButton(door.hasKey ? say("새로 만들기") : say("만들기"), size: .small) { Task { key = await plop.newDoorKey() } }
                if door.hasKey {
                    GlassButton(say("지우기"), size: .small) {
                        key = nil
                        plop.forgetDoorKey()
                    }
                }
            }
            Row(say("시험 삼아 하나 보내기"), action: { plop.testDoor() })
        }
    }

    private func copier(_ text: String, _ words: String) -> some View {
        GlassButton(.copy, words, size: .small) {
            Sender.copy(text)
            plop.remark(say("복사했어요"))
        }
    }
}

// MARK: 요즘 온 것

private struct RangGroup: View {
    let rangs: [Rang]
    let names: [String: String]
    @Environment(\.go) private var go

    var body: some View {
        VStack(alignment: .leading, spacing: Space.small) {
            SectionHead(say("요즘 온 것")).padding(.horizontal, Space.card)
            if rangs.isEmpty {
                Hint(say("아직 온 것이 없어요")).padding(.horizontal, Space.card)
            } else {
                Rows {
                    ForEach(rangs) { rang in
                        Row(
                            rang.title, sub: [names[rang.source], rang.state.name].compactMap(\.self).joined(separator: " · "),
                            note: rang.at.map { Moment.ago($0) }, opens: rang.thread != nil, action: rang.thread.map { id in { go(.thread(id)) } })
                    }
                }
            }
        }
    }
}

extension Rang.State {
    var name: String {
        switch self {
        case .new: say("답을 기다려요")
        case .go: say("맡겼어요")
        case .skip: say("그냥 뒀어요")
        case .gone: say("저절로 풀렸어요")
        case .held: say("알리지 않았어요")
        }
    }
}
