import PlopData
import PlopDesign
import PlopStore
import SwiftUI

/// 밖에서 생긴 일을 지켜보는 자리: 어디를 볼지, 지켜보는 서버, 믿는 곳, 최근 신호.
struct SignalList: View {
    @Environment(Plop.self) private var plop

    var body: some View {
        SettingLoaded(plop.auto.signals) { page in
            // 지켜볼 서버가 하나도 없으면 그 줄은 숨긴다. 아래에서 더하면 나온다
            let sources = page.sources.filter { !$0.isEmpty }, live = sources.filter(\.isOn)
            SourceGroup(sources: sources)
            WatchGroup(page: page, isResting: page.sources.first { $0.id == "server" }?.isOn == false)
            if !live.isEmpty { SignalMore(live: live, trusted: page.trusted) }
            TrustGroup(sources: sources, trusted: page.trusted)
            RangGroup(rangs: Array(page.recent.prefix(8)), names: Dictionary(sources.map { ($0.id, $0.name) }) { first, _ in first })
        }
        .padding(.top, Space.tight)
    }
}

// MARK: 어디를 볼지

private struct SourceGroup: View {
    let sources: [Signal]
    @Environment(Plop.self) private var plop

    var body: some View {
        SettingGroup(icons: true) {
            ForEach(sources) { source in
                SwitchRow(source.name, Binding { source.isOn } set: { plop.set(signal: source.id, on: $0) }, icon(source.id), sub: line(source))
            }
        }
    }

    private func line(_ source: Signal) -> String? {
        if source.error != nil { return say("연결을 확인해 주세요") }
        return source.move == .run ? say("바로 맡겨요") : nil
    }

    private func icon(_ id: String) -> Icon {
        switch id {
        case "server": .server
        case "github": .code
        case "calendar": .calendar
        case "mail": .mail
        default: .bell
        }
    }
}

/// 드물게 바꾸는 것: 묻지 않고 바로 맡기기, 믿을 곳 더하기, 다른 앱이 알릴 주소.
private struct SignalMore: View {
    let live: [Signal]
    let trusted: [String: [String]]
    @Environment(Plop.self) private var plop

    var body: some View {
        SettingFold {
            SettingGroup(say("묻지 않고 바로 맡기기")) {
                ForEach(live) { source in
                    SwitchRow(source.name, Binding { source.move == .run } set: { plop.set(signal: source.id, move: $0 ? .run : .ask) })
                }
            }
            if Novel.trust.isIn {
                // 서버와 달력은 내 것이라 처음부터 모두 믿는다. 고를 것이 있는 곳만 보인다
                ForEach(live.filter { trusted[$0.id] != nil && $0.id != "server" && $0.id != "calendar" }) { source in
                    let isAll = trusted[source.id]?.contains("*") == true
                    SettingGroup(say("\(source.short)에서 믿을 곳"), hint: say("처음 보는 곳에서 온 것은 바로 맡기지 않고 먼저 물어봐요")) {
                        SwitchRow(say("모두 믿기"), Binding { isAll } set: { plop.trust("*", in: source.id, $0) })
                        if !isAll { AddLine(source.id == "mail" ? say("믿을 메일 주소") : say("믿을 이름")) { plop.trust($0, in: source.id, true) } }
                    }
                }
            }
            #if os(macOS)
            // 이 컴퓨터 안에서만 통하는 주소라 폰에서는 쓸 데가 없다
            if let door = live.compactMap(\.door).first { DoorGroup(door: door) }
            #endif
        }
    }
}

// MARK: 서버와 사이트

private struct WatchGroup: View {
    let page: SignalPage
    /// 서버 살피기를 꺼 두었다.
    let isResting: Bool
    @Environment(Plop.self) private var plop

    var body: some View {
        if !page.watched.isEmpty {
            SettingGroup(say("지켜보는 것"), hint: isResting ? say("서버 살피기가 꺼져 있어 지금은 쉬고 있어요.") : nil, icons: true) {
                ForEach(page.watched) { WatchRow(it: $0).opacity(isResting ? 0.45 : 1) }
            }
        }
        if !page.found.isEmpty {
            let isAsking = page.watched.isEmpty && page.isOffering
            SettingGroup(isAsking ? say("서버가 멈추면 알려 드릴까요?") : say("Mac 에서 도는 것"), icons: true) {
                ForEach(page.found) { program in
                    Row(program.name, .server, sub: say("포트 \(String(program.id))"), tail: {
                        SignalWord(say("지켜보기"), isStrong: true) { plop.watch(program) }
                    })
                }
            }
            if isAsking {
                Button(say("다시 묻지 않기")) { plop.stopOffering() }
                    .buttonStyle(DimStyle()).type(.sub).foregroundStyle(Tone.faint)
                    .padding(.horizontal, Space.row).padding(.top, pick(0, 8))
            }
        }
        SettingGroup {
            SayLine(say("지켜볼 서버 · \"블로그 멈추면 알려 줘\""), say("보내기"), send: add)
        }
    }

    /// 주소만 적었으면 그대로 더하고, 말이면 본체가 읽는다. 알아듣지 못했으면 되묻는 말을 알림으로 보인다.
    private func add(_ words: String) async -> Bool {
        guard words.contains(" ") || !words.hasPrefix("http") else {
            plop.watch(url: words)
            return true
        }
        guard let answer = await plop.watch(words: words) else { return false }
        if !answer.isClear, let line = answer.line { plop.remark(line) }
        return answer.isClear
    }
}

/// 지켜보는 것 하나. 멈추면 어떻게 할지를 고르고, 목록에서 뺀다.
private struct WatchRow: View {
    let it: Watched
    @Environment(Plop.self) private var plop

    var body: some View {
        Row(it.name, isSite ? .site : .server, sub: line, tail: {
            Menu {
                Picker(say("꺼지면"), selection: Binding { it.move == .ask } set: { plop.set(watched: it.id, asks: $0) }) {
                    Text(say("알리기만")).tag(false)
                    Text(say("맡길지 묻기")).tag(true)
                }
                .pickerStyle(.inline).labelsHidden()
            } label: {
                HStack(spacing: 4) {
                    Text(it.move == .ask ? say("맡길지 묻기") : say("알리기만")).type(.value).foregroundStyle(Tone.muted)
                    Glyph(.choose, 11, .semibold).foregroundStyle(Tone.trace)
                }
                .fixedSize()
                .frame(minHeight: Extent.touch)
                .contentShape(Rectangle())
            }
            #if os(macOS)
            .menuStyle(.button).buttonStyle(.plain).fixedSize()
            #endif
            .menuIndicator(.hidden)
            .accessibilityLabel(say("꺼지면"))
            .accessibilityValue(it.move == .ask ? say("맡길지 묻기") : say("알리기만"))
            SignalWord(say("빼기")) { plop.unwatch(it.id) }
        })
    }

    private var address: URLComponents? { it.url.flatMap { URLComponents(string: $0) } }
    private var isHere: Bool { ["127.0.0.1", "localhost"].contains(address?.host) }
    private var isSite: Bool { address != nil && !isHere }

    private var line: String {
        if it.isDown { return it.since.map { say("꺼져 있어요 · \(Self.when($0))부터") } ?? say("꺼져 있어요") }
        guard let url = it.url else { return say("서비스") }
        return isHere ? address?.port.map { say("포트 \(String($0))") } ?? url : url
    }

    private static func when(_ date: Date) -> String {
        Calendar.current.isDateInToday(date) ? Moment.hour(date) : "\(Moment.short(date)) \(Moment.hour(date))"
    }
}

/// 줄 끝의 글 단추.
private struct SignalWord: View {
    private let words: String
    private let isStrong: Bool
    private let action: () -> Void

    init(_ words: String, isStrong: Bool = false, action: @escaping () -> Void) {
        self.words = words
        self.isStrong = isStrong
        self.action = action
    }

    var body: some View {
        Button(action: action) {
            Text(words).type(.value, isStrong ? .medium : .regular).foregroundStyle(isStrong ? Tone.strong : Tone.muted)
                .fixedSize()
                .frame(minHeight: Extent.touch)
                .contentShape(Rectangle())
        }
        .buttonStyle(DimStyle())
    }
}

// MARK: 믿는 곳

/// 여기 적힌 곳에서 온 것만 묻지 않고 맡긴다. 누르면 뺀다.
private struct TrustGroup: View {
    let sources: [Signal]
    let trusted: [String: [String]]

    var body: some View {
        let all = sources.flatMap { source in (trusted[source.id] ?? []).map { TrustRow(source: source, who: $0) } }
        if !all.isEmpty { SettingGroup(say("믿는 곳")) { ForEach(all, id: \.id) { $0 } } }
    }
}

private struct TrustRow: View {
    let source: Signal
    let who: String
    @Environment(Plop.self) private var plop
    @State private var isAsking = false

    var id: String { "\(source.id)|\(who)" }

    var body: some View {
        Row(name, sub: source.name, action: { isAsking = true })
            .confirm($isAsking, say("‘\(name)’ 빼기"), about: say("다음부터는 이곳에서 온 신호도 먼저 물어요."), yes: say("빼기")) { plop.trust(who, in: source.id, false) }
    }

    private var name: String { who == "*" ? say("모든 곳") : who }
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

// MARK: 최근 신호

private struct RangGroup: View {
    let rangs: [Rang]
    let names: [String: String]
    @Environment(\.go) private var go

    var body: some View {
        if !rangs.isEmpty {
            SettingGroup(say("최근 신호")) {
                ForEach(rangs) { rang in
                    Row(rang.title, sub: names[rang.source], note: rang.at.map(when), action: open(rang))
                }
            }
        }
    }

    private func open(_ rang: Rang) -> (() -> Void)? {
        guard isMac || Novel.tile.isIn, let id = rang.thread else { return nil }
        return { go(.thread(id)) }
    }

    private func when(_ date: Date) -> String { Calendar.current.isDateInToday(date) ? Moment.hour(date) : Moment.short(date) }
}
