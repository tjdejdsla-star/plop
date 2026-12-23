import PlopData
import PlopDesign
import PlopScreens
import PlopStore
import PlopWater
import SwiftUI
import UniformTypeIdentifiers

/// 첫 장면. 본체가 켜질 때까지는 물방울만 생각하고 있고, 켜지면 말과 단추가 나온다.
struct FirstHello: View {
    let plop: Plop
    let next: () -> Void
    @State private var water = WaterDirector()
    @Environment(Keeper.self) private var keeper: Keeper?

    var body: some View {
        let trouble = keeper.flatMap(CoreTrouble.init)
        let isReady = trouble == nil && plop.isTold && plop.reach == .live
        WaterStage(water, paper: Tone.page) {
            StartScene(trouble?.title ?? (isReady ? say("아이디어만 똑, 나머지는 알아서") : " "), sub: trouble?.words ?? (isReady ? say("한 줄 적으면 이 컴퓨터의 AI 가 하고, 고를 것이 생기면 물어봐요") : " ")) {
                WaterHome(radius: 72).padding(.bottom, Space.huge)
            } acts: {
                if let trouble {
                    GlassButton(trouble.label, nil, .main, size: .big, wide: true, action: trouble.fix)
                } else {
                    GlassButton(say("시작하기"), nil, .main, size: .big, wide: true, action: next)
                        .opacity(isReady ? 1 : 0).disabled(!isReady).accessibilityHidden(!isReady)
                }
            }
        }
        .animation(Move.small, value: isReady)
        .onAppear {
            // 기다리는 동안 소리는 내지 않는다
            water.sound = WaterSound(volume: 0)
            water.isThinking = !isReady
            water.appear()
        }
        .onChange(of: isReady) { water.isThinking = !isReady && trouble == nil }
        .onDisappear { water.leave() }
    }
}

/// 옛 plop 이 있을 때만 서는 장면.
struct FirstMoving: View {
    let next: () -> Void
    let skip: () -> Void

    var body: some View {
        StartScene(say("쓰던 것을 그대로 가져올까요?"), sub: say("스레드, 메모, 프로젝트와 이어 둔 폰까지 가져와요")) {
            StartMark(.tray)
        } middle: {
            MovingCard(shown: { if !$0 { skip() } }, ended: next)
        } acts: {
            GlassButton(say("나중에"), size: .big, wide: true, action: next)
        }
    }
}

struct FirstAI: View {
    let plop: Plop
    let next: () -> Void

    var body: some View {
        let all = plop.settings.engines.value?.all.filter { !$0.isHidden && ($0.ai != .local || $0.link == .ready) }
        let isReady = all?.contains { $0.link == .ready } ?? false
        StartScene(say("쓸 AI 를 이어 주세요"), sub: say("이미 쓰는 구독을 그대로 써요. 하나만 있어도 돼요")) {
            StartMark(.spark)
        } middle: {
            if let all { Rows { ForEach(all) { EngineLine(engine: $0, plop: plop) } } } else { SkeletonRows(3) }
        } acts: {
            GlassButton(isReady ? say("다음") : say("나중에"), nil, isReady ? .main : .plain, size: .big, wide: true, action: next)
            WordButton(say("새로 찾기"), .retry, step: .sub) { plop.findEngines() }
        }
        .task { await plop.settings.engines.watch() }
    }
}

private struct EngineLine: View {
    let engine: PlopData.Engine
    let plop: Plop

    var body: some View {
        Row(engine.name, sub: words) { EngineDot(engine.ai.dot).frame(width: PlopDesign.Mark.slot).accessibilityHidden(true) } tail: {
            if engine.isBusy {
                PlopDesign.Mark.running
            } else if engine.link == .ready {
                Glyph(.check, 14, .semibold).foregroundStyle(Tone.strong).accessibilityLabel(say("이어짐"))
            } else if let fix = engine.fix, let label = engine.fixLabel {
                GlassButton(label, size: .small) { plop.connect(engine: engine.id, fix) }
            }
        }
    }

    private var words: String? {
        if engine.isBusy { return say("연결하는 중") }
        return switch engine.link {
        case .ready: nil
        case .signIn: say("로그인만 하면 돼요")
        case .install: say("아직 설치하지 않았어요")
        case .missing: engine.line
        }
    }
}

/// 자주 일하는 폴더를 프로젝트로.
struct FirstFolder: View {
    let plop: Plop
    let next: () -> Void
    @State private var isPicking = false
    @State private var made: [String] = []
    @State private var isBusy = false

    var body: some View {
        StartScene(say("자주 일하는 폴더가 있나요?"), sub: say("그 폴더를 아는 채로 일해요. 없으면 넘어가도 돼요")) {
            StartMark(.folder)
        } middle: {
            if !made.isEmpty {
                Rows { ForEach(made, id: \.self) { name in Row(name) { Glyph(.check, 14, .semibold) } tail: { EmptyView() } } }
            }
        } acts: {
            if made.isEmpty {
                GlassButton(say("폴더 고르기"), .folder, .main, size: .big, wide: true) { isPicking = true }.disabled(isBusy)
                GlassButton(say("나중에"), size: .big, wide: true, action: next)
            } else {
                GlassButton(say("다음"), nil, .main, size: .big, wide: true, action: next)
                WordButton(say("하나 더 고르기"), .plus, step: .sub) { isPicking = true }
            }
        }
        .fileImporter(isPresented: $isPicking, allowedContentTypes: [.folder]) { if case .success(let folder) = $0 { add(folder) } }
    }

    private func add(_ folder: URL) {
        let name = folder.lastPathComponent
        guard !made.contains(name) else { return }
        isBusy = true
        Task {
            // 안 되면 까닭은 가게가 짧은 알림으로 말한다
            if await plop.start(project: name, on: .folder(folder.path(percentEncoded: false).trimmed)) { made.append(name) }
            isBusy = false
        }
    }
}

private extension String {
    /// 폴더의 길 끝에 붙는 빗금을 뗀다.
    var trimmed: String { count > 1 && hasSuffix("/") ? String(dropLast()) : self }
}

/// 이 Mac 의 알림. 시스템의 물음은 한 번뿐이라, 무엇을 알리는지 말한 뒤 누를 때만 띄운다.
struct FirstNotice: View {
    @Binding var allows: Bool?
    let next: () -> Void
    let skip: () -> Void
    @State private var isBusy = false

    var body: some View {
        StartScene(say("끝나면 알려 드릴까요?"), sub: say("창을 닫아도 일은 이어져요. 고를 것이 생기거나 일이 끝날 때만 알려요")) {
            StartMark(.bell, turn: true)
        } acts: {
            GlassButton(say("알림 받기"), .bell, .main, size: .big, wide: true) {
                isBusy = true
                Task {
                    allows = await Permit.ask() == .on
                    next()
                }
            }
            .disabled(isBusy)
            GlassButton(say("나중에"), size: .big, wide: true, action: next)
        }
        // 전에 이미 골랐으면 다시 묻지 않는다
        .task {
            guard let now = await Permit.now(), now != .unasked else { return }
            allows = now == .on
            skip()
        }
    }
}

struct FirstPhone: View {
    let next: () -> Void

    var body: some View {
        StartScene(say("폰에서도 이어서 쓸까요?"), sub: say("밖에서도 맡기고, 물음에 답할 수 있어요")) {
            EmptyView()
        } middle: {
            PairCode()
        } acts: {
            GlassButton(say("다음"), size: .big, wide: true, action: next)
        }
    }
}

struct FirstEnd: View {
    let finish: () -> Void

    var body: some View {
        StartScene(say("다 됐어요"), sub: words) {
            WaterDrop(size: 96)
        } acts: {
            GlassButton(say("써 보기"), nil, .main, size: .big, wide: true, action: finish)
        }
    }

    private var words: String {
        let menu = say("창을 닫아도 메뉴 막대의 물방울이 남아 있고, 로그인하면 함께 켜져요.")
        return Summon.current.sign.map { menu + " " + say("어느 앱에서나 \($0) 를 누르면 한 줄을 적을 수 있어요.") } ?? menu
    }
}
