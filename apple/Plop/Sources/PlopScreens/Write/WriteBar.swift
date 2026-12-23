import PlopData
import PlopDesign
import PlopStore
import PlopWater
import SwiftUI

/// 쓰는 칸. 모든 화면이 이것 하나를 쓴다. 쓰던 글은 `plop.pens[target]` 에 있어 화면을 옮겨도 남는다.
///
///     .bottomBar { WriteBar(.home) { line in water.sent(line.text) } }
///
/// `WaterStage` 안에 있으면 물방울이 쓰는 것과 목소리를 저절로 듣고, 글이 놓인 자리도 스스로 알린다.
public struct WriteBar: View {
    private let target: Target
    private let hint: String?
    private let sent: (Line) -> Void
    @Environment(Plop.self) private var plop

    /// sent 는 보낸 바로 그때 불린다. 말은 이미 가게에 넘어가 있다.
    public init(_ target: Target, _ hint: String? = nil, sent: @escaping (Line) -> Void = { _ in }) {
        self.target = target
        self.hint = hint
        self.sent = sent
    }

    public var body: some View {
        WriteBox(pen: plop.pens[target], plop: plop, hint: hint, sent: sent).id(target)
    }
}

private struct WriteBox: View {
    let pen: Pen
    let plop: Plop
    let hint: String?
    let sent: (Line) -> Void
    /// 스레드에 쓰는 칸이면 그 스레드. 도는 일과 쓰다 만 말을 본다.
    @State private var chat: OpenChat?
    @State private var ears = Ears()
    @State private var picks = Picks()
    @State private var turn = SendTurn.after
    @Environment(WaterDirector.self) private var water: WaterDirector?
    @Environment(\.go) private var go

    var body: some View {
        Composer {
            AddButton(pen: pen, plop: plop, chat: chat, listen: listen)
        } field: {
            VStack(alignment: .leading, spacing: 0) {
                Tray(pen: pen)
                if change != nil, !pen.isEmpty { TurnChooser(turn: $turn, canChange: pen.files.isEmpty) }
                if ears.isOn { Wave(ears: ears) }
                if let problem = ears.problem { EarsProblem(problem: problem) { ears.drop() } }
                editor
            }
        } tail: {
            if ears.isOn {
                GlassButton(.check, say("받아쓰기 끝내기")) { ears.stop() }
            } else {
                SeatButton(pen: pen, plop: plop, thread: chat?.id)
            }
            slot
        }
        .overlay(alignment: .top) { PickList(picks: picks) { pick($0) }.alignmentGuide(.top) { $0[.bottom] + 6 } }
        .takesDrops(pen, plop)
        .onChange(of: pen.text) { heard() }
        .onChange(of: ears.words) { pen.text = ears.words }
        .onChange(of: ears.loudness) { water?.heard(loudness: ears.loudness) }
        .onChange(of: chat?.draft) { old, new in
            // 다른 기기에서 이어 쓴 말. 여기서 그사이 고쳤으면 두고 본다
            if let new, new != pen.text, pen.text == (old ?? "") { pen.text = new }
        }
        .onAppear(perform: open)
        .onDisappear { ears.drop() }
    }

    private var editor: some View {
        @Bindable var pen = pen
        return Editor(
            $pen.text, going == nil ? hint ?? say("할 일을 적어 주세요") : say("이어서 할 말을 적어 주세요"), focus: $pen.isTyping, send: send,
            paste: { Clip(pen: pen, plop: plop).take($0) }, keys: key
        )
        .waterField(edges: EdgeInsets(), size: TypeStep.body.size)
    }

    /// 으뜸 단추의 자리. 도는 중이면 멈추기, 쓴 것이 없으면 말하기, 있으면 보내기.
    @ViewBuilder private var slot: some View {
        if !pen.isEmpty || ears.isOn {
            GlassButton(.send, say("보내기"), .main, action: send).disabled(pen.isEmpty)
        } else if canStop {
            GlassButton(.stop, say("멈추기"), .main, keys: "esc") { stop() }
        } else {
            GlassButton(.mic, say("말로 쓰기"), action: listen)
        }
    }

    private var going: Int? {
        switch pen.target {
        case .thread: chat?.going
        case .job(let id): plop.work.going.contains { $0.id == id } ? id : nil
        default: nil
        }
    }

    /// 바뀐 말대로 하게 할 수 있는 일. 여러 AI 가 견주는 동안에는 하나만 바꾸면 견줄 것이 달라진다.
    private var change: Int? { chat?.racing.isEmpty == false ? nil : going }

    /// plop 이 쓰는 중인 답.
    private var answering: Int? {
        switch pen.target {
        case .thread: chat?.answering
        case .home: plop.home.reply.flatMap { $0.isDone ? nil : $0.id }
        default: nil
        }
    }

    private var canStop: Bool { going != nil || answering != nil }

    private func stop() {
        if let chat, !chat.racing.isEmpty {
            plop.cancel(race: chat.racing)
        } else if let answering {
            plop.stop(talk: answering)
        } else if let going {
            plop.cancel(job: going)
        }
    }

    // MARK: 누르기

    private func open() {
        guard case .thread(let id) = pen.target, chat == nil else { return }
        let opened = plop.threads.open(id)
        chat = opened
        // 쓰다 만 말은 작업실의 줄에 적혀 있다. 작업실을 거치지 않고 열었을 수 있다
        plop.threads.bench.know()
        if pen.text.isEmpty { pen.text = opened.draft }
    }

    private func heard() {
        water?.heard(pen.text)
        chat?.write(pen.text)
        picks.look(at: pen.text, plop: plop, project: pen.project ?? chat?.chat?.project)
    }

    private func send() {
        ears.stop()
        if let branch = pen.branch, let thread = chat?.id { return fork(thread, branch) }
        guard let line = pen.take(changing: turn == .now && pen.files.isEmpty ? change : nil) else { return }
        plop.send(line)
        sent(line)
        turn = .after
        picks.close()
    }

    /// 여기까지를 들고 새 스레드로. 안 되면 쓴 말을 그대로 둔다.
    private func fork(_ thread: Int, _ branch: Branching) {
        let words = pen.text
        pen.branch = nil
        pen.text = ""
        Task {
            if let new = await plop.fork(thread: thread, after: branch.job, words) {
                go(.thread(new))
            } else {
                (pen.branch, pen.text) = (branch, words)
            }
        }
    }

    private func listen() {
        pen.isTyping = false
        ears.start(after: pen.text)
    }

    private func pick(_ hit: Hit) {
        pen.choose(hit, for: picks.word)
        picks.close()
    }

    private func key(_ key: EditorKey) -> Bool {
        if picks.key(key, choose: pick) { return true }
        guard key == .escape, pen.isEmpty, canStop else { return false }
        stop()
        return true
    }
}

/// 일을 하는 중에 쓴 말을 언제 전할지.
enum SendTurn: Hashable { case after, now }

private struct TurnChooser: View {
    @Binding var turn: SendTurn
    /// 파일이 붙은 말은 하던 일에 끼워 넣을 수 없다.
    let canChange: Bool

    var body: some View {
        HStack(spacing: Space.tight) {
            choice(.after, say("끝나면 이어서"))
            choice(.now, say("지금 반영")).disabled(!canChange)
        }
        .padding(.bottom, Space.small)
        .onChange(of: canChange) { if !canChange { turn = .after } }
    }

    private func choice(_ value: SendTurn, _ words: String) -> some View {
        let isOn = turn == value
        return Button { turn = value } label: {
            Text(words)
                .type(.sub, isOn ? .semibold : .regular)
                .foregroundStyle(isOn ? Tone.strong : Tone.faint)
                .padding(.horizontal, 10)
                .frame(minHeight: 26)
                .background(isOn ? Tone.chosen : .clear, in: Capsule())
                .contentShape(Capsule())
        }
        .buttonStyle(.plain)
        .accessibilityAddTraits(isOn ? .isSelected : [])
    }
}
