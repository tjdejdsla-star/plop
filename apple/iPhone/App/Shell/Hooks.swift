import BackgroundTasks
import PlopDesign
import PlopGlance
import PlopScreens
import PlopStore
import PlopWater
import UIKit
import UserNotifications

/// iOS 가 앱을 부르는 곳: 켜짐, 알림, 기기 번호, 아이콘을 길게 누름, 뒤에서 잠깐.
@Observable final class Hooks: NSObject, UIApplicationDelegate {
    static let refresh = "\(Bundle.main.bundleIdentifier ?? "plop").refresh"

    let links = Paired.links()
    /// 밖에서 부른 것. 화면이 듣고 나면 비운다.
    var knock: Knock?
    @ObservationIgnored private lazy var bell = Bell { [weak self] in self?.knock = $0 }
    @ObservationIgnored private lazy var telling = Telling(links.computers)
    @ObservationIgnored private var isFront = false { didSet { telling.isFront = isFront } }
    @ObservationIgnored private var rest = UIBackgroundTaskIdentifier.invalid

    func application(_ app: UIApplication, didFinishLaunchingWithOptions options: [UIApplication.LaunchOptionsKey: Any]?) -> Bool {
        let center = UNUserNotificationCenter.current()
        center.delegate = bell
        center.setNotificationCategories(NoticeKind.all)
        app.shortcutItems = Self.shortcuts
        telling.start()
        NotificationCenter.default.addObserver(forName: .plopOpen, object: nil, queue: .main) { [weak self] note in
            let url = note.object as? URL
            MainActor.assumeIsolated { self?.knock = url.flatMap(Knock.init(_:)) }
        }
        Task { await Bells.lay(Taste.sound().pack) }
        // 허용을 묻는 창은 뜨지 않는다. 기기 번호는 바뀔 수 있어 켤 때마다 받는다
        if Paired.isReal { app.registerForRemoteNotifications() }
        #if DEBUG
        if Trial.isQuiet { center.requestAuthorization(options: [.provisional, .alert, .sound, .badge]) { _, _ in } }
        #endif
        return true
    }

    func application(_ app: UIApplication, configurationForConnecting session: UISceneSession, options: UIScene.ConnectionOptions) -> UISceneConfiguration {
        if let item = options.shortcutItem { knock = URL(string: item.type).flatMap(Knock.init(_:)) }
        let made = UISceneConfiguration(name: nil, sessionRole: session.role)
        made.delegateClass = SceneHook.self
        return made
    }

    // MARK: 앞과 뒤

    func appear() {
        isFront = true
        links.appear()
    }

    /// 뒤로 간다. 되돌리기를 기다리던 것까지 보내고 줄을 놓을 시간을 iOS 에 청한다.
    func vanish() {
        isFront = false
        plan()
        let app = UIApplication.shared
        rest = app.beginBackgroundTask { [weak self] in self?.endRest() }
        Task {
            await telling.rest()
            await links.vanish()
            endRest()
        }
    }

    private func endRest() {
        guard rest != .invalid else { return }
        UIApplication.shared.endBackgroundTask(rest)
        rest = .invalid
    }

    // MARK: 뒤에서 새로 고침

    /// iOS 가 틈날 때 부른다. 다음에 열었을 때와 위젯이 묵은 것을 보이지 않게 한다.
    func refresh() async {
        plan()
        await glance()
    }

    private func plan() {
        guard Paired.isReal, !links.computers.all.isEmpty else { return }
        let wish = BGAppRefreshTaskRequest(identifier: Self.refresh)
        wish.earliestBeginDate = .now + 15 * 60
        try? BGTaskScheduler.shared.submit(wish)
    }

    /// 잠깐 이어 새 소식을 받고 놓는다.
    @discardableResult private func glance() async -> Bool {
        guard !isFront, let plop = links.computers.plop else { return false }
        links.appear()
        for _ in 0..<40 where !plop.isTold && !Task.isCancelled { try? await Task.sleep(for: .milliseconds(500)) }
        let isNew = plop.isTold
        await telling.tell()
        if !isFront { await links.vanish() }
        return isNew
    }

    // MARK: 푸시

    func application(_ app: UIApplication, didRegisterForRemoteNotificationsWithDeviceToken token: Data) {
        links.push(token, sandbox: Self.isSandbox)
    }

    /// 소리 없는 알림: 다른 기기에서 본 알림을 거두고 새 소식을 받아 둔다.
    func application(_ app: UIApplication, didReceiveRemoteNotification info: [AnyHashable: Any], fetchCompletionHandler done: @escaping (UIBackgroundFetchResult) -> Void) {
        let gone = info["clear"] as? [String] ?? []
        Task {
            await Bell.clear(gone)
            done(await glance() ? .newData : .noData)
        }
    }

    /// 개발용으로 서명한 앱은 애플의 시험 길로 알림을 받는다. 스토어의 앱에는 이 파일이 없다.
    nonisolated static var isSandbox: Bool {
        #if targetEnvironment(simulator)
        true
        #else
        guard let file = Bundle.main.url(forResource: "embedded", withExtension: "mobileprovision"), let data = try? Data(contentsOf: file) else { return false }
        let text = String(decoding: data, as: UTF8.self)
        guard let key = text.range(of: "<key>aps-environment</key>") else { return false }
        return text[key.upperBound...].prefix(80).contains("development")
        #endif
    }

    // MARK: 아이콘을 길게

    private static var shortcuts: [UIApplicationShortcutItem] {
        var all = [("write", say("빠른 입력"), "square.and.pencil")]
        if Novel.touch.isIn {
            all += [("thread/new", say("새 스레드"), "plus.bubble"), ("turns", say("내 차례"), "circle.inset.filled"), ("search", say("찾기"), "magnifyingglass")]
        }
        return all.map { place, title, icon in
            UIApplicationShortcutItem(type: "plop://\(place)", localizedTitle: title, localizedSubtitle: nil, icon: UIApplicationShortcutIcon(systemImageName: icon))
        }
    }
}

/// 앱이 이미 떠 있을 때 아이콘에서 고른 것. 주소로 바꿔 한 길(`onOpenURL`)로 보낸다.
final class SceneHook: NSObject, UIWindowSceneDelegate {
    func windowScene(_ scene: UIWindowScene, performActionFor item: UIApplicationShortcutItem, completionHandler done: @escaping (Bool) -> Void) {
        guard let url = URL(string: item.type) else { return done(false) }
        scene.open(url, options: nil, completionHandler: done)
    }
}
