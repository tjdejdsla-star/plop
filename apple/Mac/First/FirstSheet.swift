import PlopData
import PlopDesign
import PlopScreens
import PlopStore
import SwiftUI
import UniformTypeIdentifiers

/// 처음 켠 사람의 창에 덮는 한 장. 묻지 않는다: 줄마다 정해 둔 값이 있고, 단추는 "시작하기" 하나다.
struct FirstSheet: View {
    let plop: Plop
    /// AI 없이 둘러보러 간다. AI 를 이을 때까지 다시 뜨지 않는다.
    let skip: () -> Void
    let done: () -> Void
    @State private var choices = FirstChoices()

    var body: some View {
        // 쓸 AI 가 하나도 없으면 그것부터 잇는다. 이어지면 저절로 다음 장이 된다
        let engines = plop.settings.engines.value.map { Self.known($0.all) }, hasNone = engines.map { all in !all.contains { $0.link == .ready } } ?? false
        GeometryReader { room in
            ZStack {
                Color.black.opacity(0.42).contentShape(Rectangle()).onTapGesture {}.accessibilityHidden(true)
                if let engines {
                    let width = min(hasNone ? 640 : 880, room.size.width - 48)
                    FirstPlate(width: width) {
                        if hasNone {
                            FirstBare(plop: plop, engines: engines, skip: skip)
                        } else {
                            FirstWhole(plop: plop, engines: engines, choices: choices, width: width, most: room.size.height - 48, done: done)
                        }
                    }
                }
            }
        }
        .ignoresSafeArea()
        .task { await plop.settings.engines.watch() }
        .accessibilityAddTraits(.isModal)
    }

    /// 안내에 세우는 차례.
    static let order: [AI] = [.claude, .codex, .gemini, .local]

    /// AI 마다 하나씩. 덧붙인 계정은 설정에서 본다.
    private static func known(_ engines: [PlopData.Engine]) -> [PlopData.Engine] {
        order.compactMap { ai in engines.first { $0.ai == ai && !$0.isHidden && ($0.hasWay || ai == .local) } }
    }
}

/// 로고와 언어, 큰 제목.
private struct FirstHead: View {
    let title: String
    let sub: String
    let gap: CGFloat

    var body: some View {
        VStack(alignment: .leading, spacing: 0) {
            HStack {
                BrandMark(height: 20).foregroundStyle(Tone.strong)
                Spacer()
                LanguageMenu()
            }
            .frame(height: 28)
            Text(title).type(28, .semibold).foregroundStyle(Tone.text).accessibilityAddTraits(.isHeader).padding(.top, gap)
            Text(sub).type(15).foregroundStyle(Tone.faint).padding(.top, 8)
        }
        .frame(maxWidth: .infinity, alignment: .leading)
        .padding(.horizontal, 36)
    }
}

// MARK: - 다 있는 한 장

private struct FirstWhole: View {
    let plop: Plop
    let engines: [PlopData.Engine]
    let choices: FirstChoices
    let width: CGFloat
    let most: CGFloat
    let done: () -> Void
    @State private var tall: CGFloat = 520
    /// 머리와 바닥의 높이.
    private static let ends: CGFloat = 211
    /// 두 칸이 이보다 낮아지지 않는다: 오른쪽 칸의 줄마다 67, 그 위의 이름과 아래의 도움말.
    private var least: CGFloat { (choices.tells == nil ? 3 : 4) * 67 + 88 }

    var body: some View {
        VStack(spacing: 0) {
            FirstHead(title: say("첫 대화 준비하기"), sub: say("Mac에서 로그인하세요. 계정은 설정 › AI에서 바꿔요."), gap: 16).padding(.top, 24)
            ScrollView {
                HStack(alignment: .top, spacing: 28) {
                    VStack(alignment: .leading, spacing: 0) {
                        FirstOld()
                        ai
                        FirstFolders(choices: choices).padding(.top, 22)
                    }
                    .frame(width: (width - 100) * 1.22 / 2.22)
                    FirstRules(plop: plop, choices: choices).frame(maxWidth: .infinity)
                }
                .frame(minHeight: least, alignment: .top)
                .padding(.horizontal, 36)
                .padding(.vertical, 18)
                .onGeometryChange(for: CGFloat.self) { $0.size.height } action: { tall = $0 }
            }
            .scrollBounceBehavior(.basedOnSize)
            .frame(height: min(tall, max(200, most - Self.ends)))
            FirstFoot(isBusy: choices.isBusy) {
                Task {
                    await choices.start(plop)
                    done()
                }
            }
        }
    }

    private var ai: some View {
        FirstSection(title: say("1. AI 연결"), sub: say("\(engines.count { $0.link == .ready })개 연결됨")) {
            ForEach(engines) { engine in
                if engine.id != engines.first?.id { FirstRule() }
                FirstEngine(engine: engine, plop: plop)
            }
        }
    }
}

/// 이 컴퓨터에 옛 plop 이 있을 때만 보이는 카드.
private struct FirstOld: View {
    @State private var isThere = false

    var body: some View {
        MovingCard(shown: { isThere = $0 })
            .frame(height: isThere ? nil : 0, alignment: .top)
            .clipped()
            .opacity(isThere ? 1 : 0)
            .allowsHitTesting(isThere)
            .accessibilityHidden(!isThere)
            .padding(.bottom, isThere ? 22 : 0)
    }
}

private struct FirstFolders: View {
    @Bindable var choices: FirstChoices
    @State private var showsAll = false
    private static let most = 3

    var body: some View {
        FirstSection(title: say("2. 일할 폴더"), sub: say("프로젝트가 돼요")) {
            ForEach($choices.folders.prefix(showsAll ? .max : Self.most)) { $folder in
                FirstFolderRow(folder: $folder)
                FirstRule()
            }
            if !showsAll, choices.folders.count > Self.most {
                line(say("더 보기 \(choices.folders.count - Self.most)개"), .down, 11) { withAnimation(.easeOut(duration: 0.2)) { showsAll = true } }
                FirstRule()
            }
            line(say("폴더 연결 (선택)"), .plus, 12, action: add)
        }
    }

    private func line(_ words: String, _ icon: Icon, _ size: CGFloat, action: @escaping () -> Void) -> some View {
        Button(action: action) {
            HStack(spacing: 10) {
                Glyph(icon, size, .semibold).frame(width: 18)
                Text(words).type(14)
                Spacer()
            }
            .foregroundStyle(Tone.faint)
            .padding(.horizontal, 16)
            .frame(height: 42)
            .contentShape(Rectangle())
        }
        .buttonStyle(.plain)
    }

    private func add() {
        let panel = NSOpenPanel()
        panel.canChooseDirectories = true
        panel.canChooseFiles = false
        panel.prompt = say("더하기")
        panel.message = say("plop 이 일할 폴더를 고르세요")
        if panel.runModal() == .OK, let url = panel.url { choices.add(url) }
    }
}

/// 권한과 화면.
private struct FirstRules: View {
    let plop: Plop
    @Bindable var choices: FirstChoices
    @State private var showsPhone = false
    @State private var showsDoors = false

    var body: some View {
        VStack(alignment: .leading, spacing: 12) {
            FirstSection(title: say("3. 권한과 화면"), sub: say("언제든 설정에서 바꿔요")) {
                FirstRow(title: say("권한"), sub: say("처음만 묻고 기억해요")) { levels }
                FirstRule()
                if let tells = choices.tells {
                    FirstRow(title: say("알림"), sub: say("일이 끝나거나 내 차례가 오면 알려요")) { Knob(say("알림"), Binding { tells } set: { choices.tells = $0 }) }
                    FirstRule()
                }
                FirstRow(title: say("일하는 동안 Mac 깨워 두기"), sub: say("작업 중에만 적용")) { Knob(say("일하는 동안 Mac 깨워 두기"), $choices.isAwake) }
                FirstRule()
                FirstRow(title: say("보기"), sub: choices.steps == .open ? say("AI 가 돌린 명령과 바뀐 줄까지 보여요") : say("쉬운 말 한 줄로 보여요")) {
                    Chooser($choices.steps, [Choice(.folded, say("간단히")), Choice(.open, say("자세히"))], .track).fixedSize()
                }
                if Novel.first.isIn {
                    FirstRule()
                    FirstRow(title: say("아이폰 잇기"), sub: say("밖에서도 맡기고 답할 수 있어요")) {
                        FirstButton(words: say("QR 보기")) { showsPhone = true }
                            .popover(isPresented: $showsPhone, arrowEdge: .leading) { PairCode().padding(24).frame(width: 320) }
                    }
                    FirstRule()
                    FirstRow(title: say("macOS 의 허용"), sub: say("파일과 폴더, 손쉬운 사용, 화면 기록")) {
                        FirstButton(words: say("열기")) { showsDoors = true }
                            .popover(isPresented: $showsDoors, arrowEdge: .leading) { FirstDoors(plop: plop).frame(width: 380) }
                    }
                }
            }
            hint
        }
        .task {
            if await Permit.now() == .unasked { choices.tells = true }
            await plop.settings.permission.settle()
        }
    }

    private var level: Level { choices.level ?? plop.settings.permission.value?.level ?? .basic }

    private var levels: some View {
        DeskMenu(say("권한")) {
            [[Level.read, .basic, .manual, .auto].map { one in MenuItem("\(one.name) · \(one.line)", chosen: one == level) { choices.level = one } }]
        } face: {
            HStack(spacing: 5) {
                Text(level.name).type(13, .semibold).foregroundStyle(Tone.text)
                Glyph(.down, 9, .semibold).foregroundStyle(Tone.faint)
            }
            .padding(.horizontal, 10)
            .frame(height: 28)
            .overlay { RoundedRectangle(cornerRadius: 8, style: .continuous).strokeBorder(Tone.deep, lineWidth: 1) }
        }
        .fixedSize()
        .help(level.line)
    }

    private var hint: some View {
        HStack(spacing: 6) {
            Glyph(.shield, 13).frame(width: 13)
            VStack(alignment: .leading, spacing: 3) {
                Text(say("‘이번 주 일정 정리해 줘’라고 보내세요. 진행 상황은 작업실에, 답할 일은 알림에 보여요."))
                if Novel.first.isIn, let keys = Summon.current.sign { Text(say("어느 앱에서나 \(keys) 를 누르면 한 줄을 적을 수 있어요")) }
            }
            .fixedSize(horizontal: false, vertical: true)
        }
        .type(12)
        .foregroundStyle(Tone.faint)
    }
}

private struct FirstFoot: View {
    let isBusy: Bool
    let start: () -> Void

    var body: some View {
        VStack(spacing: 0) {
            FirstRule()
            HStack {
                Text(say("이 안내는 설정 › 도움말에서 다시 볼 수 있어요.")).type(12).foregroundStyle(Tone.faint)
                Spacer()
                Button(action: start) {
                    HStack(spacing: 8) {
                        if isBusy { ProgressView().controlSize(.small).scaleEffect(0.7).tint(Tone.page) }
                        Text(isBusy ? say("시작하는 중") : say("시작하기")).type(14, .semibold)
                        Text(verbatim: "⌘↵").type(11, .medium).opacity(0.75)
                            .padding(.horizontal, 5)
                            .frame(height: 18)
                            .overlay { RoundedRectangle(cornerRadius: 4, style: .continuous).strokeBorder(Tone.page.opacity(0.35), lineWidth: 1) }
                    }
                    .foregroundStyle(Tone.page)
                    .padding(.horizontal, 18)
                    .frame(height: 38)
                    .glassEffect(.regular.tint(Tone.strong).interactive(), in: Capsule())
                    .contentShape(Capsule())
                }
                .buttonStyle(.plain)
                .keyboardShortcut(.return, modifiers: .command)
                .disabled(isBusy)
            }
            .padding(.horizontal, 36)
            .padding(.top, 16)
            .padding(.bottom, 22)
        }
    }
}

// MARK: - AI 가 하나도 없을 때

private struct FirstBare: View {
    let plop: Plop
    let engines: [PlopData.Engine]
    let skip: () -> Void
    @State private var isLooking = false

    var body: some View {
        VStack(spacing: 0) {
            FirstHead(title: say("먼저 AI 하나를 연결하세요"), sub: say("서비스를 고르고 Mac에서 로그인하세요."), gap: 22).padding(.top, 30)
            VStack(alignment: .leading, spacing: 12) {
                VStack(spacing: 0) {
                    // 이 컴퓨터에 없는 것까지 늘 네 줄이다
                    ForEach(FirstSheet.order, id: \.self) { ai in
                        if ai != FirstSheet.order.first { FirstRule() }
                        FirstStarter(ai: ai, engine: engines.first { $0.ai == ai }, plop: plop)
                    }
                }
                .firstBox()
                FirstWait(words: say("설치 후 자동으로 연결을 확인해요."))
            }
            .padding(.horizontal, 36)
            .padding(.top, 24)
            .padding(.bottom, 22)
            FirstRule()
            HStack {
                FirstButton(words: isLooking ? say("찾는 중") : say("지금 다시 찾기"), action: look).disabled(isLooking)
                Spacer()
                FirstButton(words: say("AI 없이 둘러보기"), action: skip)
            }
            .padding(.horizontal, 36)
            .padding(.top, 16)
            .padding(.bottom, 22)
        }
        // 설치나 로그인은 앱 밖에서 끝난다
        .task {
            while !Task.isCancelled {
                try? await Task.sleep(for: .seconds(5))
                if !Task.isCancelled { _ = await plop.findEngines().value }
            }
        }
    }

    private func look() {
        isLooking = true
        Task {
            _ = await plop.findEngines().value
            isLooking = false
        }
    }
}
