import AppIntents
import PlopData
import PlopGlance
import PlopStore

/// 단축어에서 고르는 스레드 하나.
struct ThreadEntity: AppEntity {
    static let typeDisplayRepresentation: TypeDisplayRepresentation = "스레드"
    static let defaultQuery = ThreadQuery()

    let id: Int
    var title: String
    var project: String?

    var displayRepresentation: DisplayRepresentation {
        DisplayRepresentation(title: "\(title)", subtitle: project.map { "\($0)" })
    }
}

struct ThreadQuery: EntityStringQuery {
    /// 요즘 스레드. 닿지 않으면 고를 것이 없다.
    private func recent() async -> [ThreadEntity] {
        guard let errand = try? Errand(), let chats = try? await errand.wire.ask(API.threads()) else { return [] }
        return chats.map { ThreadEntity(id: $0.id, title: $0.title, project: $0.project) }
    }

    func suggestedEntities() async throws -> [ThreadEntity] { await recent() }

    func entities(matching text: String) async throws -> [ThreadEntity] {
        await recent().filter { $0.title.localizedStandardContains(text) || $0.project?.localizedStandardContains(text) == true }
    }

    /// 만들어 둔 단축어는 컴퓨터가 꺼져 있어도 그 스레드를 연다.
    func entities(for ids: [Int]) async throws -> [ThreadEntity] {
        let known = await recent()
        return ids.map { id in known.first { $0.id == id } ?? ThreadEntity(id: id, title: String(localized: "스레드")) }
    }
}

/// 고른 스레드를 앱에서 연다.
struct OpenThread: OpenIntent {
    static let title: LocalizedStringResource = "스레드 열기"
    static let description = IntentDescription("고른 스레드를 plop 앱에서 열어요.")
    static let openAppWhenRun = true

    @Parameter(title: "스레드", requestValueDialog: "어느 스레드를 열까요?") var target: ThreadEntity

    @MainActor func perform() async throws -> some IntentResult {
        NotificationCenter.default.post(name: .plopOpen, object: URL(string: "plop://thread/\(target.id)"))
        return .result()
    }
}
