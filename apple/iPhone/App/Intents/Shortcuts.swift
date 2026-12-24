import AppIntents
import PlopGlance

/// 앱을 깔면 바로 쓸 수 있는 단축어. Siri 에 부르는 말은 우리말과 영어를 함께 둔다.
struct Shortcuts: AppShortcutsProvider {
    static var appShortcuts: [AppShortcut] {
        AppShortcut(
            intent: HandOver(), phrases: ["\(.applicationName)에 보내기", "\(.applicationName) 보내기", "Ask \(.applicationName)"],
            shortTitle: "plop 에 보내기", systemImageName: "paperplane")
        AppShortcut(
            intent: WriteIntent(), phrases: ["\(.applicationName) 빠른 입력", "\(.applicationName) 열고 쓰기", "Write in \(.applicationName)"],
            shortTitle: "빠른 입력", systemImageName: "square.and.pencil")
        AppShortcut(
            intent: AskTurns(), phrases: ["\(.applicationName) 내 차례", "\(.applicationName) 내 차례 알려 줘", "What needs me in \(.applicationName)"],
            shortTitle: "내 차례 묻기", systemImageName: "circle.inset.filled")
        AppShortcut(
            intent: KeepMemo(), phrases: ["\(.applicationName)에 메모하기", "\(.applicationName) 메모", "Save a note in \(.applicationName)"],
            shortTitle: "메모에 담기", systemImageName: "note.text")
        AppShortcut(
            intent: OpenThread(), phrases: ["\(.applicationName) 스레드 열기", "Open a thread in \(.applicationName)"],
            shortTitle: "스레드 열기", systemImageName: "bubble.left")
    }
}

struct PhoneIntents: AppIntentsPackage {
    static var includedPackages: [any AppIntentsPackage.Type] { [GlanceIntents.self] }
}
