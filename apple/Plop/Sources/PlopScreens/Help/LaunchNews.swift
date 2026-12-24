import MetricKit
import PlopDesign
import PlopStore
import SwiftUI

public extension View {
    /// 앱을 켠 뒤 한 번 알리는 것: 지난번에 멈춘 기록, 새 판에서 달라진 것, 받을 새 판. 창 가운데 하나에만 붙인다.
    func tellsNews() -> some View { modifier(LaunchNews()) }
}

private struct LaunchNews: ViewModifier {
    @Environment(Plop.self) private var plop
    @Environment(\.go) private var go
    @Environment(\.openURL) private var open
    @Environment(Updater.self) private var updater: Updater?
    @AppStorage("news.seen") private var seen = ""
    @AppStorage("update.told") private var told = ""

    func body(content: Content) -> some View {
        content
            .onAppear { CrashLog.shared.start { crash() } }
            .task {
                guard isReal else { return }
                try? await Task.sleep(for: .seconds(4))
                changes()
            }
            .task(id: found) {
                guard isReal, let found else { return }
                try? await Task.sleep(for: .seconds(9))
                if !Task.isCancelled { update(found) }
            }
    }

    /// 시험판은 진짜 앱의 기록을 건드리지 않는다.
    private var isReal: Bool {
        #if DEBUG
        Trial.links || Trial.tellsNews
        #else
        true
        #endif
    }

    /// 처음 켠 사람에게는 "새 판"이 뜻이 없다.
    private func changes() {
        let now = Bundle.main.version
        defer { seen = now }
        #if DEBUG
        let isNew = seen != now && !seen.isEmpty || Trial.tellsNews
        #else
        let isNew = seen != now && !seen.isEmpty
        #endif
        guard isNew, plop.word == nil else { return }
        plop.tell(say("새 판이에요"), say("달라진 것 보기"), isWay: true) { go(.settings(.about, at: "/new")) }
    }

    private var found: String? { if case .found(let new) = updater?.state { new.version.description } else { nil } }

    /// 같은 판은 하루에 한 번만 말한다.
    private func update(_ version: String) {
        let day = version + " " + Date.now.formatted(.iso8601.year().month().day())
        guard told != day, plop.word == nil else { return }
        told = day
        plop.tell(say("새 판이 있어요"), say("올리기")) { Task { await updater?.take() } }
    }

    private func crash() {
        plop.tell(say("지난번에 멈췄어요"), say("기록 보기"), isWay: true) { plop.sendFeedback(open) }
    }
}

/// 앱이 멈춘 기록. 이 기기에만 두고, 사람이 누를 때만 새 글에 채워 연다. 저절로 보내지 않는다.
final class CrashLog: NSObject, MXMetricManagerSubscriber {
    static let shared = CrashLog()
    nonisolated static let key = "crash.last"
    private var found: (() -> Void)?

    /// macOS 와 iOS 는 지난번에 멈춘 까닭을 다음에 켤 때 준다.
    func start(_ found: @escaping () -> Void) {
        if self.found == nil { MXMetricManager.shared.add(self) }
        self.found = found
    }

    /// 새 글에 붙이고 비운다.
    func take() -> String? {
        defer { UserDefaults.standard.removeObject(forKey: Self.key) }
        return UserDefaults.standard.string(forKey: Self.key)
    }

    nonisolated func didReceive(_ payloads: [MXDiagnosticPayload]) {
        guard let crash = payloads.flatMap({ $0.crashDiagnostics ?? [] }).last else { return }
        let lines = [
            say("지난번에 plop 이 멈췄어요."), say("판: \(crash.metaData.applicationBuildVersion)"), "OS: \(crash.metaData.osVersion)",
            crash.exceptionType.map { say("예외: \("\($0)")") }, crash.signal.map { say("신호: \("\($0)")") },
            crash.terminationReason.map { say("까닭: \(String($0.prefix(300)))") },
        ]
        UserDefaults.standard.set(lines.compactMap(\.self).joined(separator: "\n"), forKey: Self.key)
        Task { @MainActor in
            try? await Task.sleep(for: .seconds(2))
            self.found?()
        }
    }
}

extension Plop {
    /// 공개 저장소의 새 글을 연다. 멈춘 기록이 있으면 함께 채우고, 주소에 다 담기지 않으면 복사해 둔다.
    func sendFeedback(_ open: OpenURLAction) {
        let core = gear.machine.value?.version
        let crash = CrashLog.shared.take()
        let whole = Feedback.url(core: core, title: crash == nil ? say("의견") : say("멈췄어요"), more: crash)
        if let crash, let whole, whole.absoluteString.count > 6000 {
            Sender.copy(crash)
            Feedback.url(core: core, title: say("멈췄어요"), more: say("(충돌 기록을 여기에 붙여 넣어 주세요)")).map { open($0) }
            tell(say("충돌 기록을 복사했어요 · 붙여 넣어 주세요"))
        } else if let whole {
            open(whole)
        }
    }
}
