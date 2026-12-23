#if os(iOS)
import AppIntents
import Foundation
import PlopStore
import WidgetKit

/// 위젯의 단추. 앱을 열지 않고 답한다. 잠겨 있으면 먼저 풀어야 한다.
public struct AnswerIntent: AppIntent {
    public static let title: LocalizedStringResource = "답하기"
    public static let isDiscoverable = false
    public static let authenticationPolicy = IntentAuthenticationPolicy.requiresAuthentication

    @Parameter(title: "ask") public var ask: String
    @Parameter(title: "act") public var act: String

    public init() {}
    public init(ask: String, act: String) { (self.ask, self.act) = (ask, act) }

    public func perform() async throws -> some IntentResult {
        await Answer(ask, act).give()
        // 누른 위젯은 iOS 가 새로 그리지만 옆에 둔 다른 위젯은 그대로다
        WidgetCenter.shared.reloadAllTimelines()
        return .result()
    }
}

/// 실시간 현황의 단추. 앱 안에서 돌아서, 답한 뒤 현황까지 바로 고친다.
public struct LiveAnswerIntent: LiveActivityIntent {
    public static let title: LocalizedStringResource = "답하기"
    public static let isDiscoverable = false
    public static let authenticationPolicy = IntentAuthenticationPolicy.requiresAuthentication

    @Parameter(title: "ask") public var ask: String
    @Parameter(title: "act") public var act: String

    public init() {}
    public init(ask: String, act: String) { (self.ask, self.act) = (ask, act) }

    public func perform() async throws -> some IntentResult {
        await Answer(ask, act).give()
        if let glance = Kept.read()?.glance { await Doing.fix(to: glance) }
        WidgetCenter.shared.reloadAllTimelines()
        return .result()
    }
}

/// 앱을 열고 쓰는 칸을 띄운다. 제어 센터, 잠금 화면 아래의 단추, 동작 버튼, 단축어가 함께 쓴다.
public struct WriteIntent: AppIntent {
    public static let title: LocalizedStringResource = "plop 에 쓰기"
    public static let description = IntentDescription("plop 앱을 열고 바로 쓸 수 있는 칸을 띄워요.")
    public static let openAppWhenRun = true

    public init() {}

    @MainActor public func perform() async throws -> some IntentResult {
        if let url = Spot.write { NotificationCenter.default.post(name: .plopOpen, object: url) }
        return .result()
    }
}

public extension Notification.Name {
    /// 밖에서 부른 자리(`object` 는 `plop://` 주소). 앱의 틀이 듣는다.
    static let plopOpen = Notification.Name("plop.open")
}

/// 이 꾸러미의 손들을 앱과 위젯이 알게 한다.
public struct GlanceIntents: AppIntentsPackage {}
#endif
