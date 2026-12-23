import ActivityKit
import Foundation
import PlopData
import PlopGlance
import PlopStore

/// 실시간 현황 하나를 띄우고, 고치고, 닫는다. iOS 에 묻는 일이 수십 밀리초 걸려 화면 줄에서 하지 않는다.
actor Doings {
    /// 이보다 짧게 끝나는 일은 띄우지 않는다.
    private static let patience: TimeInterval = 15

    /// 떠 있는 현황의 번호. 현황 자체는 줄을 넘겨 들고 있을 수 없어 그때그때 찾는다.
    private var shown: String?
    private var state: DoingState?
    /// 하는 중이 이어지기 시작한 때.
    private var since: Date?
    private var last = Glance()
    private var isFront = false
    /// 본체가 밀어 넣어 주기로 했다.
    private var isPushed = false
    private var later: Task<Void, Never>?
    private var tokens: Task<Void, Never>?

    func hear(_ glance: Glance, isFront: Bool) async {
        (last, self.isFront) = (glance, isFront)
        if glance.works.isEmpty { since = nil } else if since == nil { since = .now }
        await settle()
    }

    private func settle() async {
        later?.cancel()
        later = nil
        adopt()
        guard let shown else { return begin() }
        guard let next = DoingState(last) else { return finishSoon() }
        guard next != state else { return }
        state = next
        await Self.change(shown, to: next)
    }

    /// 앱이 꺼졌다 켜져도 떠 있던 것을 이어받는다. 둘이면 하나만 남긴다.
    private func adopt() {
        guard shown == nil else { return }
        let all = Activity<Doing>.activities.filter { $0.activityState == .active || $0.activityState == .stale }
        shown = all.first?.id
        state = all.first?.content.state
        for extra in all.dropFirst().map(\.id) { Task { await Self.end(extra) } }
    }

    // MARK: 띄우기

    private func begin() {
        guard isFront, let since, let first = DoingState(last) else { return }
        let left = Self.patience - Date.now.timeIntervalSince(since)
        guard left <= 0 else { return again(in: left) }
        guard ActivityAuthorizationInfo().areActivitiesEnabled else { return }
        let content = ActivityContent(state: first, staleDate: .now + Doing.stale)
        let name = Doing(computer: Computer.hereID)
        // 밀어 넣는 길이 없는 곳(시뮬레이터, 알림을 끈 폰)에서도 띄우기는 한다
        let made = (try? Activity.request(attributes: name, content: content, pushType: .token)) ?? (try? Activity.request(attributes: name, content: content))
        shown = made?.id
        state = first
        isPushed = false
        if let shown { listen(shown) }
    }

    private func again(in seconds: TimeInterval) {
        later = Task { [weak self] in
            try? await Task.sleep(for: .seconds(seconds + 0.1))
            if !Task.isCancelled { await self?.settle() }
        }
    }

    /// 현황마다 받는 번호를 본체에 알린다. 그 길이 없는 본체는 안 된다고 답한다.
    private func listen(_ id: String) {
        tokens?.cancel()
        guard Paired.isReal else { return }
        tokens = Task { [weak self] in
            guard let tokens = Self.find(id)?.pushTokenUpdates else { return }
            for await token in tokens {
                let call = API.live(token: token, activity: id, isSandbox: Hooks.isSandbox)
                let isTaken = (try? await Errand().wire.tell(call)) != nil
                await self?.mark(isTaken)
            }
        }
    }

    private func mark(_ isTaken: Bool) { isPushed = isTaken }

    // MARK: 닫기

    /// 다 끝났다. 다음 일이 곧바로 이어질 수 있어 10초 기다렸다가 끝났다고 말하고, 20초 뒤에 거둔다.
    private func finishSoon() {
        later = Task { [weak self] in
            try? await Task.sleep(for: .seconds(10))
            if !Task.isCancelled { await self?.finish() }
        }
    }

    private func finish() async {
        guard let shown, let state, DoingState(last) == nil else { return }
        (self.shown, self.state) = (nil, nil)
        tokens?.cancel()
        await Self.end(shown, saying: .over(last, after: state))
    }

    func rest() async {
        isFront = false
        later?.cancel()
        guard !isPushed, !Self.isKept, let shown else { return }
        (self.shown, state) = (nil, nil)
        tokens?.cancel()
        await Self.end(shown)
    }

    // MARK: 떠 있는 것

    private static func find(_ id: String) -> Activity<Doing>? { Activity<Doing>.activities.first { $0.id == id } }

    private static func change(_ id: String, to state: DoingState) async {
        await find(id)?.update(ActivityContent(state: state, staleDate: .now + Doing.stale))
    }

    /// 할 말이 있으면 잠깐 보이고, 없으면 바로 거둔다.
    private static func end(_ id: String, saying state: DoingState? = nil) async {
        await find(id)?.end(state.map { ActivityContent(state: $0, staleDate: nil) }, dismissalPolicy: state == nil ? .immediate : .after(.now + 20))
    }

    /// 시험판에서 `-keep YES` 면 앱을 나가도 남긴다. 잠금 화면의 모습을 볼 때 쓴다.
    private static var isKept: Bool {
        #if DEBUG
        UserDefaults.standard.bool(forKey: "keep")
        #else
        false
        #endif
    }
}
