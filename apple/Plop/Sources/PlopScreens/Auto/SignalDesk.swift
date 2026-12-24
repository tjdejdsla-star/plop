#if os(macOS)
import PlopData
import PlopDesign
import PlopStore
import SwiftUI

/// 밖에서 생긴 일을 지켜보는 자리 하나: 생기면 어떻게 할지, 믿는 곳, 지난 기록. 서버는 지켜보는 것들도.
struct SignalDesk: View {
    private let id: String
    @Environment(Plop.self) private var plop

    init(_ id: String) { self.id = id }

    var body: some View {
        if let page = plop.auto.signals.value, let signal = page.sources.first(where: { $0.id == id }) {
            sheet(signal, page).id(id)
        } else {
            DeskBlank(plop.auto.signals.value == nil ? say("불러오는 중이에요") : say("지금은 없는 신호예요"))
        }
    }

    private func sheet(_ signal: Signal, _ page: SignalPage) -> some View {
        DeskDoc(signal.name) {
            DeskRows {
                DeskFact(say("생기면")) {
                    DeskPicks(
                        Binding { signal.move } set: { plop.set(signal: id, move: $0) },
                        [Choice(.ask, say("먼저 묻기")), Choice(.run, say("바로 맡기기"))])
                }
                if let error = signal.error { DeskTell(say("문제"), error) }
            }
            if id == "server" { ServerRows(page: page) } else if let about = signal.about { DeskDuty(about) }
            DeskRows(say("믿는 곳")) {
                ForEach(page.trusted[id] ?? [], id: \.self) { who in
                    DeskFact(who == "*" ? say("모든 곳") : who) { DeskPill(say("빼기")) { plop.trust(who, in: id, false) } }
                }
            }
            // 서버와 달력은 내 것이라 처음부터 모두 믿는다
            if let trusted = page.trusted[id], !["server", "calendar"].contains(id) { TrustMore(id: id, isAll: trusted.contains("*")) }
            if let door = signal.door { DoorRows(door: door) }
            DeskRows(say("지난 기록")) {
                ForEach(page.recent.filter { $0.source == id }.prefix(8)) { DeskPast(at: $0.at, text: $0.title, thread: $0.thread) }
            }
        } dock: {
            if id == "server" { DeskAsk(say("블로그 멈추면 알려 줘"), send: watch) }
        }
    }

    /// 주소만 적었으면 그대로 더하고, 말이면 본체가 읽는다. 알아듣지 못했으면 되묻는 말을 알린다.
    private func watch(_ words: String) async -> Bool {
        guard words.contains(" ") || !words.hasPrefix("http") else {
            plop.watch(url: words)
            return true
        }
        guard let answer = await plop.watch(words: words) else { return false }
        if !answer.isClear, let line = answer.line { plop.remark(line) }
        return answer.isClear
    }
}

private struct ServerRows: View {
    let page: SignalPage
    @Environment(Plop.self) private var plop

    var body: some View {
        DeskRows(say("지켜보는 서버")) {
            ForEach(page.watched) { one in
                DeskFact(one.name, note: Self.note(one)) {
                    DeskValue(
                        say("꺼지면"), Binding { one.move == .tell } set: { plop.set(watched: one.id, asks: !$0) },
                        [Choice(true, say("알리기만")), Choice(false, say("맡길지 묻기"))])
                    DeskPill(say("빼기")) { plop.unwatch(one.id) }
                }
            }
        }
        DeskRows(say("이 Mac 에서 켜져 있는 것")) {
            ForEach(page.found) { one in
                DeskFact(one.name, note: say("포트 \(String(one.id))")) { DeskPill(say("지켜보기")) { plop.watch(one) } }
            }
        }
    }

    private static func note(_ one: Watched) -> String {
        if one.isDown { return one.since.map { say("꺼져 있어요 · \(Moment.whole($0))부터") } ?? say("꺼져 있어요") }
        guard let url = one.url else { return say("서비스") }
        let parts = URLComponents(string: url)
        guard ["127.0.0.1", "localhost"].contains(parts?.host) else { return url }
        return parts?.port.map { say("포트 \(String($0))") } ?? url
    }
}

/// 믿을 곳을 더하는 자리. 드물게 쓴다.
private struct TrustMore: View {
    let id: String
    let isAll: Bool
    @Environment(Plop.self) private var plop
    @State private var who = ""

    var body: some View {
        DeskFold(say("믿는 곳 더하기")) {
            DeskSwitch(say("모두 믿기"), Binding { isAll } set: { plop.trust("*", in: id, $0) })
            if !isAll {
                HStack(spacing: 8) {
                    let hint = id == "mail" ? say("믿을 메일 주소") : say("믿을 이름")
                    TextField(text: $who, prompt: Text(hint).foregroundStyle(Tone.hint)) { Text(hint) }.textFieldStyle(.plain).onSubmit(add)
                    DeskPill(say("더하기"), action: add).disabled(said.isEmpty)
                }
                .padding(.leading, 16)
                .padding(.trailing, 12)
                .frame(minHeight: 46)
            }
            DeskTell(say("처음 보는 곳에서 온 것은 바로 맡기지 않고 먼저 물어봐요")).foregroundStyle(Tone.muted)
        }
    }

    private var said: String { who.trimmingCharacters(in: .whitespacesAndNewlines) }

    private func add() {
        guard !said.isEmpty else { return }
        plop.trust(said, in: id, true)
        who = ""
    }
}

/// 다른 앱이나 서비스가 알릴 주소와 열쇠.
private struct DoorRows: View {
    let door: Signal.Door
    @Environment(Plop.self) private var plop
    @State private var key: String?

    var body: some View {
        DeskFold(say("다른 앱이 알릴 주소")) {
            DeskFact(say("주소"), note: door.url) { copier(door.url) }
            DeskFact(say("열쇠"), note: key ?? (door.hasKey ? say("만들어 둔 것이 있어요") : say("아직 없어요"))) {
                if let key { copier(key) }
                DeskPill(door.hasKey ? say("새로 만들기") : say("만들기")) { Task { key = await plop.newDoorKey() } }
                if door.hasKey {
                    DeskPill(say("지우기")) {
                        key = nil
                        plop.forgetDoorKey()
                    }
                }
            }
            DeskGo { plop.testDoor() } label: { Text(say("시험 삼아 하나 보내기")).type(14, .medium) }
            DeskTell(hint).foregroundStyle(Tone.muted)
        }
    }

    private var hint: String {
        if key != nil { return say("다시 볼 수 없으니 지금 옮겨 적어 두세요") }
        return door.hasKey ? say("열쇠는 \(door.header) 머리말에 적어요") : say("열쇠를 만들어 다른 앱에 적어 두면 그 앱의 일을 plop 이 받아요")
    }

    private func copier(_ text: String) -> some View {
        DeskPill(say("복사")) {
            Sender.copy(text)
            plop.remark(say("복사했어요"))
        }
    }
}
#endif
