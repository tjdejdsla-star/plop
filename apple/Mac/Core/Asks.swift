import AppIntents
import AppKit
import PlopData
import PlopScreens
import PlopStore

// 단축어와 Spotlight 에서 부르는 것들. 앱을 앞에 내지 않고 한다. 시험판의 것은 사람의 단축어 앱에 보이지 않게 감춘다.

struct HandOverIntent: AppIntent {
    static let title: LocalizedStringResource = "plop 에 맡기기"
    static let description = IntentDescription("한 줄을 plop 에 보내요")
    #if DEBUG
    static let isDiscoverable = false
    #endif
    static let supportedModes: IntentModes = .background

    @Parameter(title: "맡길 일", inputOptions: String.IntentInputOptions(multiline: true)) var words: String
    @Dependency private var tend: Tend

    static var parameterSummary: some ParameterSummary { Summary("\(\.$words) 맡기기") }

    @MainActor func perform() async throws -> some IntentResult & ProvidesDialog {
        let line = words.trimmingCharacters(in: .whitespacesAndNewlines)
        guard !line.isEmpty else { throw $words.needsValueError("무엇을 맡길까요?") }
        guard let plop = tend.computers.plop else { return .result(dialog: "plop 이 아직 켜지지 않았어요") }
        plop.send(Line(line))
        // 이어져 있지 않아도 적어 두었다가 보낸다
        return .result(dialog: plop.reach == .live ? "맡겼어요" : "plop 이 켜지면 바로 보낼게요")
    }
}

struct QuickIntent: AppIntent {
    static let title: LocalizedStringResource = "한 줄 쓰기"
    static let description = IntentDescription("어느 앱에서나 plop 의 한 줄 창을 열어요")
    #if DEBUG
    static let isDiscoverable = false
    #endif
    static let supportedModes: IntentModes = .background
    @Dependency private var tend: Tend

    @MainActor func perform() async throws -> some IntentResult {
        tend.outside?.quick.open()
        return .result()
    }
}

struct TurnsIntent: AppIntent {
    static let title: LocalizedStringResource = "내 차례 보기"
    static let description = IntentDescription("답을 기다리는 것이 몇 개인지 알려 줘요")
    #if DEBUG
    static let isDiscoverable = false
    #endif
    static let supportedModes: IntentModes = .background
    @Dependency private var tend: Tend

    @MainActor func perform() async throws -> some IntentResult & ReturnsValue<Int> & ProvidesDialog {
        let turns = tend.computers.plop?.work.turns ?? []
        guard let first = turns.first else { return .result(value: 0, dialog: "기다리는 것이 없어요") }
        return .result(value: turns.count, dialog: "내 차례 \(turns.count)개. \(first.title)")
    }
}

#if !DEBUG
/// 단축어 앱을 열지 않아도 바로 쓸 수 있게 미리 놓아 두는 것. 시험판이 사람의 단축어에 섞이지 않게 배포판에만 든다.
nonisolated struct ReadyShortcuts: AppShortcutsProvider {
    static var appShortcuts: [AppShortcut] {
        AppShortcut(intent: HandOverIntent(), phrases: ["\(.applicationName)에 맡기기", "Hand over to \(.applicationName)"], shortTitle: "맡기기", systemImageName: "square.and.pencil")
        AppShortcut(intent: QuickIntent(), phrases: ["\(.applicationName) 한 줄 쓰기", "Quick line in \(.applicationName)"], shortTitle: "한 줄 쓰기", systemImageName: "text.cursor")
        AppShortcut(intent: TurnsIntent(), phrases: ["\(.applicationName) 내 차례", "My turn in \(.applicationName)"], shortTitle: "내 차례", systemImageName: "bell")
    }
}
#endif
