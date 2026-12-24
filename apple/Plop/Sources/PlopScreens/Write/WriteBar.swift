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

    /// hint 를 안 주면 자리에 맞는 말이 나온다. sent 는 보낸 바로 그때 불린다. 말은 이미 가게에 넘어가 있다.
    public init(_ target: Target, _ hint: String? = nil, sent: @escaping (Line) -> Void = { _ in }) {
        self.target = target
        self.hint = hint
        self.sent = sent
    }

    /// 넓힌 창에 든 칸. 뒤에 있는 칸과 같은 것을 고치고, 보내면 닫힌다.
    static func large(_ target: Target, _ plop: Plop, tall: CGFloat, close: @escaping () -> Void) -> some View {
        WriteBox(pen: plop.pens[target], plop: plop, hint: target.hint, large: .init(tall: tall, close: close)) { _ in }
    }

    public var body: some View {
        WriteBox(pen: plop.pens[target], plop: plop, hint: hint ?? target.hint, large: nil, sent: sent).id(target).keepsKeys()
    }
}

extension EnvironmentValues {
    /// 오간 말 아래에 놓인 칸이다. AI 를 고르는 단추는 더하기 안에만 있다.
    @Entry var isInTalk = false
    /// 아래 탭 바로 위에 놓인 화면이다. 앱의 틀이 알린다.
    @Entry public var isOverTabs = false
}

struct WriteBox: View {
    /// 넓힌 창에 든 칸: 글의 높이와 닫기. 보내기는 뒤에 있는 칸에 맡긴다.
    struct Large {
        let tall: CGFloat
        let close: () -> Void
    }

    let pen: Pen
    let plop: Plop
    let hint: String
    let large: Large?
    let sent: (Line) -> Void
    /// 스레드에 쓰는 칸이면 그 스레드. 도는 일과 쓰다 만 말을 본다.
    @State private var chat: OpenChat?
    @State private var ears = Ears()
    @State private var tape = Tape()
    @State private var picks = Picks()
    /// 펴진 채로 두어야 하는 작은 판이 떠 있나.
    @State private var showsFolder = false
    @State private var near = Nearby()
    /// 폴더 단추의 자리와, 찾는 판을 열 때 글을 쓰던 중이었나.
    @State private var seed = CGRect.zero
    @State private var wasTyping = false
    @State private var width: CGFloat = 0
    @State private var height: CGFloat = 0
    /// Mac 의 높은 창. 칸이 조금 넉넉해진다.
    @State private var isTall = false
    @State private var isAimed = false
    /// 넓힌 창의 커서. 뒤에 있는 칸의 것과 따로 둔다.
    @State private var isTypingHere = true
    /// Mac 의 보기 방식. 간단히면 드물게 쓰는 단추를 뺀다.
    @AppStorage(Taste.Key.manner) private var manner = Taste.Manner.detail
    @Environment(WaterDirector.self) private var water: WaterDirector?
    @Environment(\.go) private var go
    @Environment(\.barMost) private var most
    @Environment(\.isInTalk) private var isInTalk
    @Environment(\.isOverTabs) private var isOverTabs
    @Environment(\.dynamicTypeSize) private var textSize

    var body: some View {
        VStack(spacing: 0) {
            above
            Composer(open: isOpen, isTall: isTall || large != nil, isAimed: isAimed, foot: foot) { lead } field: { field } more: { more } side: { side } tail: { slot } top: { files }
            .simultaneousGesture(folds)
            .onGeometryChange(for: CGFloat.self, of: { [most] in min($0.size.width - 2 * Extent.barSide, most) }) { width = $0 }
            .onGeometryChange(for: CGFloat.self, of: \.size.height) { height = $0 }
            #if os(macOS)
            .onGeometryChange(for: Bool.self, of: { $0.frame(in: .global).maxY > 930 }) { isTall = $0 }
            #endif
            #if os(iOS)
            .background {
                Color.clear.popup($showsFolder, .bloom(from: seed)) {
                    FolderFinder(pen: pen, plop: plop, spot: spot) { showsFolder = false }
                }
                .padding(.horizontal, Extent.barSide)
            }
            #endif
        }
        .popup(Binding { !picks.hits.isEmpty } set: { if !$0 { picks.close() } }, .above(pick(8, 12))) { PickList(picks: picks, most: most) { take($0) }.keepsKeys() }
        .padding(.top, large == nil ? pick(8, pen.target == .home ? 14 : 20) : 0)
        .takesDrops(pen, plop, isAimed: isMac ? $isAimed : nil)
        .tellsRefusal(pen)
        .onChange(of: pen.text) { heard() }
        .onChange(of: pen.isTyping) { if isMac, !pen.isTyping { picks.close() } }
        .onChange(of: pen.asked) { if large == nil { send() } }
        .onChange(of: ears.words) { pen.text = ears.words }
        .onChange(of: ears.loudness) { water?.heard(loudness: ears.loudness) }
        .onChange(of: chat?.draft) { old, new in
            // 다른 기기에서 이어 쓴 말. 여기서 그사이 고쳤으면 두고 본다
            if let new, new != pen.text, pen.text == (old ?? "") { pen.text = new }
        }
        // 폴더를 찾고 나면 쓰던 자리로 돌아온다
        .onChange(of: showsFolder) { if showsFolder { wasTyping = pen.isTyping } else if wasTyping { pen.isTyping = true } }
        .onAppear(perform: open)
        // 메뉴는 누르자마자 다 찬 채로 떠야 한다
        .task(id: [spot.project ?? "", "\(spot.thread ?? 0)", pen.isTyping ? "1" : "", isSpotKnown ? "1" : ""]) {
            plop.settings.engines.know()
            plop.settings.permission.know()
            if pen.target.picksProject { plop.projects.cards.know() }
            if isSpotKnown { await near.know(spot, plop) }
        }
        .onDisappear {
            ears.drop()
            tape.drop()
        }
    }

    /// Mac 은 붙인 것을 글과 한 판에 담는다.
    @ViewBuilder private var files: some View { if isMac, pen.hasFiles { FilesStrip(pen: pen).padding(.horizontal, -12) } }

    @ViewBuilder private var lead: some View {
        AddButton(
            pen: pen, plop: plop, chat: chat, spot: spot, near: near, canNow: change != nil, stop: canStop ? { stop() } : nil,
            listen: listen, record: record, find: { (seed, showsFolder) = ($0, true) }
        )
        .disabled(ears.isOn || tape.isOn)
        if showsSeat, !tape.isOn { SeatButton(pen: pen, plop: plop) }
        #if os(iOS)
        if case .room(let name) = pen.target, pen.targets.isEmpty, !tape.isOn {
            Button { go(.room(name, .hand)) } label: {
                Glyph(.branch, 16, .medium).foregroundStyle(Tone.muted).frame(width: 44, height: 44).contentShape(Circle())
            }
            .buttonStyle(PressStyle())
            .accessibilityLabel(say("스레드에 나눠 맡기기"))
        }
        #endif
    }

    @ViewBuilder private var field: some View {
        if tape.isOn { TapeLine(tape: tape) } else if let large { page(large) } else { editor }
    }

    @ViewBuilder private var more: some View {
        if !isMac || manner == .detail { FolderButton(pen: pen, plop: plop, spot: spot, near: near, open: $showsFolder, seed: $seed).disabled(ears.isOn) }
        if isMac { AimButton(pen: pen, plop: plop, project: spot.project, most: width < 423 ? 84 : 150) }
    }

    @ViewBuilder private var side: some View {
        LevelButton(pen: pen, plop: plop, thread: spot.thread, project: spot.project, isRoomy: isRoomy).disabled(ears.isOn)
        if isMac {
            if width > 378, manner == .detail { GlassButton(.look, say("보낼 내용 확인"), size: .small) { go(.look(pen.target)) } }
            if manner == .detail, large == nil { GlassButton(.widen, say("입력창 넓히기"), size: .small) { go(.wide(pen.target)) } }
        } else if !pen.isEmpty, !ears.isOn {
            ComposerTool(say("받아쓰기"), action: listen) { Glyph(.mic, 18, .medium).foregroundStyle(Tone.strong) }
        }
    }

    private var isOpen: Bool { ((large == nil ? pen.isTyping : isTypingHere) || showsFolder) && !tape.isOn }

    /// 아래 탭 위에서는, 글자판이 올라와 있으면 더, 띄운다.
    private var foot: CGFloat { large == nil ? pick(isTall ? 19 : 15, isOverTabs ? (pen.isTyping ? 16 : 12) : 8) : 0 }

    /// 아이폰의 스레드와 대화 기록과 결과에서는 고른 AI 가 있을 때만 보인다. 고르는 자리는 더하기 안에도 있다.
    private var showsSeat: Bool {
        if isMac || pen.seat != nil || pen.rivals.count > 1 { return true }
        return switch pen.target {
        case .home, .new: !isInTalk
        default: false
        }
    }

    /// 스레드가 열리기 전에는 어느 프로젝트인지 모른다.
    private var isSpotKnown: Bool { chat == nil || chat?.chat != nil }

    /// 이 말이 놓일 자리. 가까운 폴더와 물려받는 권한이 이것을 따른다.
    private var spot: Nearby.Spot {
        switch pen.target {
        case .room(let name): return Nearby.Spot(project: name)
        case .job(let id):
            let page = plop.work.page(job: id).value
            return Nearby.Spot(project: page?.job.project, thread: page?.thread)
        default: return Nearby.Spot(project: pen.project ?? chat?.chat?.project, thread: chat?.id)
        }
    }

    /// 아이폰에서 단추들을 놓고도 권한의 이름이 들어갈 자리가 남나. 글자를 아주 크게 했으면 방패만 둔다.
    private var isRoomy: Bool {
        guard !isMac else { return true }
        var tools: CGFloat = 132 + 10
        if showsSeat { tools += 44 }
        if case .room = pen.target, pen.targets.isEmpty { tools += 44 }
        if !pen.isEmpty { tools += 44 }
        return !textSize.isAccessibilitySize && width - 44 - tools >= 36 + (pen.level == .read ? 80 : 57)
    }

    /// 칸 위에 뜨는 것: 듣고 있다는 말, 붙인 것, 정해 둔 것, 답하려는 말.
    private var above: some View {
        let out: CGFloat = pen.target.isDocked ? -Extent.barSide : 0
        return VStack(alignment: .leading, spacing: 0) {
            Group {
                if let words = pen.foundWords { Text(words).type(.sub).foregroundStyle(Tone.faint).padding(.leading, 20 + out).transition(.opacity) }
                if ears.isOn || tape.isOn {
                    Text(ears.isOn ? say("받아쓰기 중") : say("녹음 중")).type(.sub).foregroundStyle(Tone.faint).padding(.leading, 20 + out).transition(.opacity)
                }
                Tray(pen: pen, showsNow: change != nil && pen.isNow, filesInset: isMac ? nil : pen.target.isDocked ? out : 6, citedInset: 6 + out)
            }
            .padding(.bottom, Space.small)
            if let problem = ears.problem ?? tape.problem {
                EarsProblem(problem: problem, isTape: tape.problem != nil) {
                    ears.drop()
                    tape.drop()
                }
            }
        }
        .frame(maxWidth: most, alignment: .leading)
        .padding(.horizontal, Extent.barSide)
        .animation(.easeOut(duration: 0.3), value: ears.isOn || tape.isOn)
    }

    /// 넓힌 창의 글. 돌아옴 글쇠는 줄을 바꾼다.
    private func page(_ large: Large) -> some View {
        Editor(Bindable(pen).text, "", size: 16, gap: 5, fills: true, focus: $isTypingHere, paste: { Clip(pen: pen, plop: plop).take($0) })
            .accessibilityLabel(words)
            .frame(height: large.tall)
            .padding(.vertical, 3)
    }

    /// 빈 칸에 적어 둔 말. 첫 화면에서 프로젝트를 골랐거나 보낼 곳을 바꿨으면 그것에 맞게.
    private var words: String {
        if isMac, pen.target.picksProject, let project = pen.project { return say("\(project)에 요청") }
        if !pen.targets.isEmpty { return say("공통 요청") }
        return pen.whole.map { Target.room($0).hint } ?? hint
    }

    private var editor: some View {
        @Bindable var pen = pen
        return Editor(
            $pen.text, words, lines: isMac || isOpen ? 1...(isTall ? 8 : 5) : 1...1, size: pick(isTall ? 15 : 14.5, nil), focus: $pen.isTyping, send: send,
            paste: { Clip(pen: pen, plop: plop).take($0) }, keys: key
        )
        .waterField(edges: EdgeInsets(), size: pick(isTall ? 15 : 14.5, TypeStep.body.size))
    }

    // MARK: 으뜸 단추

    /// 듣는 중이면 그만 듣기, 쓴 것이 있으면 보내기, 비었으면 말로 하기(Mac 은 늘 보내기).
    private var slot: some View {
        let (icon, words): (Icon, String) =
            tape.isOn ? (.stop, say("녹음 멈추고 붙이기")) : ears.isOn ? (.stop, say("말 끝내기")) : pen.isEmpty && !isMac ? (.mic, say("말로 하기")) : (.send, say("보내기"))
        return GlassButton(icon, words, .main, keys: isMac && icon == .send ? (large == nil ? say("(↩), 줄바꿈 (⇧↩)") : "(⌘↩)") : nil) {
            if tape.isOn { keepTape() } else if ears.isOn { ears.stop() } else if pen.isEmpty { listen() } else { send() }
        }
        .disabled(!pen.isEmpty && pen.coming > 0 || isMac && pen.isEmpty && !ears.isOn)
        .keyboardShortcut(isMac ? KeyboardShortcut(.return, modifiers: .command) : nil)
        .contentTransition(.symbolEffect(.replace))
        .overlay { if ears.isOn || tape.isOn { HearRing() } }
        .animation(Move.small, value: icon)
    }

    private var going: Int? {
        switch pen.target {
        case .thread: chat?.going
        case .job(let id): plop.work.going.contains { $0.id == id } ? id : nil
        default: nil
        }
    }

    /// 바뀐 말대로 하게 할 수 있는 일. 여러 AI 가 견주는 동안에는 하나만 바꾸면 견줄 것이 달라진다. 파일이 붙은 말도 끼워 넣을 수 없다.
    private var change: Int? { chat?.racing.isEmpty == false || !pen.files.isEmpty ? nil : going }

    /// 하던 일이나 쓰는 중인 답이 있나.
    private var canStop: Bool { pen.target == .home ? plop.home.answering != nil : chat?.canStop ?? (going != nil) }

    private func stop() {
        if let chat {
            plop.stop(thread: chat.id)
        } else if pen.target == .home, let talk = plop.home.answering {
            plop.stop(talk: talk)
        } else if let going {
            plop.cancel(job: going)
        }
    }

    // MARK: 누르기

    private func open() {
        // 사진을 찍을 때만: 이 글을 쳐 둔 모습으로 연다
        if let typed = UserDefaults.standard.string(forKey: "typed"), pen.isEmpty {
            pen.text = typed
            pen.isTyping = true
        }
        // Mac 의 첫 화면은 열자마자 쓸 수 있다
        if isMac, pen.target == .home { pen.isTyping = true }
        if pen.target == .home, pen.seat == nil, let kept = UserDefaults.standard.string(forKey: SeatButton.key) { pen.seat = Engines.Seat(engine: kept) }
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
        // 넓힌 창에서 고치는 글은 뒤에 있는 칸도 듣는다
        if large == nil, pen.isTyping { picks.look(at: pen.text, plop: plop, project: pen.project ?? chat?.chat?.project) } else { picks.close() }
    }

    private func send() {
        ears.cut()
        if let large {
            guard pen.isReady else { return }
            large.close()
            return pen.ask()
        }
        forgetLostSeat()
        #if os(iOS)
        if pen.isReady, let lately = pen.pointing { return gather(lately) }
        #endif
        if let branch = pen.branch, let thread = chat?.id { return fork(thread, branch) }
        guard let line = pen.take(changing: pen.isNow ? change : nil) else { return }
        plop.send(line)
        sent(line)
        picks.close()
    }

    #if os(iOS)
    /// 말이 요즘 찍은 그림을 가리킨다. 찾아 붙여 보여 주고, 찾은 것이 없으면 그대로 보낸다.
    private func gather(_ lately: Lately) {
        let words = pen.text
        Task { if !(await pen.gather(lately)), pen.text == words { send() } }
    }
    #endif

    /// 고른 뒤에 끊기거나 꺼진 AI 면 알아서로 되돌린다.
    private func forgetLostSeat() {
        guard let seat = pen.seat, let engines = plop.settings.engines.value?.all else { return }
        if !engines.contains(where: { $0.id == seat.engine && $0.isUsable }) { pen.seat = nil }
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

    private func record() {
        pen.isTyping = false
        tape.start()
    }

    private func keepTape() {
        if let got = tape.stop() { Clip(pen: pen, plop: plop).take(voice: got.url, seconds: got.seconds) } else { pen.refusal = .short }
    }

    private func take(_ hit: Hit) {
        pen.choose(hit, for: picks.word)
        picks.close()
    }

    private func key(_ key: EditorKey) -> Bool {
        if picks.key(key, choose: take) { return true }
        guard key == .escape else { return false }
        if pen.isEmpty, canStop { stop() } else { pen.isTyping = false }
        return true
    }

    /// 아래로 짧게 쓸면 접힌다. 긴 글을 굴리는 손짓과 섞이지 않게, 칸이 높을 때는 단추 줄에서 시작한 것만 본다.
    private var folds: some SwiftUI.Gesture {
        DragGesture(minimumDistance: 14).onChanged { drag in
            guard !isMac, isOpen, !showsFolder, height - foot < 120 || drag.startLocation.y >= height - foot - 48 else { return }
            if drag.translation.height > 24, drag.translation.height > abs(drag.translation.width) * 1.5 { pen.isTyping = false }
        }
    }
}
