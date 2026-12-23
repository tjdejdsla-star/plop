import AppIntents
import PlopGlance

/// 앱을 깔면 바로 쓸 수 있는 단축어. Siri 에 부르는 말은 우리말과 영어를 함께 둔다.
struct Shortcuts: AppShortcutsProvider {
    static var appShortcuts: [AppShortcut] {
        AppShortcut(
            intent: HandOver(), phrases: ["\(.applicationName)에 맡기기", "\(.applicationName)에게 시키기", "\(.applicationName)에 물어보기", "Ask \(.applicationName)"],
            shortTitle: "맡기기", systemImageName: "arrow.up.circle")
        AppShortcut(
            intent: AskTurns(), phrases: ["\(.applicationName) 내 차례", "\(.applicationName) 내 차례 알려 줘", "What needs me in \(.applicationName)"],
            shortTitle: "내 차례 묻기", systemImageName: "circle.inset.filled")
        AppShortcut(
            intent: KeepMemo(), phrases: ["\(.applicationName)에 메모하기", "\(.applicationName) 메모", "Save a note in \(.applicationName)"],
            shortTitle: "메모에 담기", systemImageName: "note.text")
        AppShortcut(
            intent: OpenThread(), phrases: ["\(.applicationName) 스레드 열기", "Open a thread in \(.applicationName)"],
            shortTitle: "스레드 열기", systemImageName: "bubble.left")
        AppShortcut(
            intent: WriteIntent(), phrases: ["\(.applicationName)에 쓰기", "\(.applicationName) 바로 쓰기", "Write in \(.applicationName)"],
            shortTitle: "바로 쓰기", systemImageName: "square.and.pencil")
    }
}

struct PhoneIntents: AppIntentsPackage {
    static var includedPackages: [any AppIntentsPackage.Type] { [GlanceIntents.self] }
}
