import Foundation

/// 아이폰의 아래 탭과, 탭마다 밀어 넣은 화면들. 껐다 켜도 보던 자리에서 다시 연다.
@Observable public final class Paths {
    public enum Tab: String, CaseIterable, Identifiable, Sendable {
        case home, memos, bench, projects
        public var id: Self { self }
    }

    public var tab: Tab {
        didSet {
            extra = nil
            if tab != oldValue { keep() }
        }
    }
    /// 탭에는 없지만 서랍에서 골라 제자리에 놓인 화면(자동화, 만든 것). 탭을 고르면 사라진다.
    public private(set) var extra: Place?
    /// 이름을 눌러 들어간 프로젝트. 목록이 거기를 펼치고 그 자리로 굴려 둔다. 같은 이름으로 다시 들어가도 새것이다.
    public private(set) var entered: Entered?
    public struct Entered: Equatable, Sendable {
        public let room: String
        let turn: Int
    }
    private var stacks: [Tab: [Place]] = [:] { didSet { if stacks != oldValue { keep() } } }
    @ObservationIgnored private let kept: UserDefaults?
    @ObservationIgnored private let name: String

    /// `kept` 에 보던 자리를 남긴다. 컴퓨터마다 스레드의 번호가 달라 컴퓨터의 이름표(`of`)로 따로 남긴다.
    public init(_ place: Place? = nil, keeping kept: UserDefaults? = nil, of computer: String = "") {
        self.kept = kept
        name = "seen.\(computer)"
        let old = kept?.dictionary(forKey: name) as? [String: [String]] ?? [:]
        tab = old["tab"]?.first.flatMap(Tab.init) ?? .home
        for tab in Tab.allCases {
            let places = (old[tab.rawValue] ?? []).compactMap { URL(string: $0).flatMap { Place($0) } }
            if !places.isEmpty { stacks[tab] = places }
        }
        if let place { land(place) }
    }

    public subscript(tab: Tab) -> [Place] {
        get { stacks[tab] ?? [] }
        set { stacks[tab] = newValue }
    }

    /// 서랍에서 고른 화면을 제자리에 놓는다. 밀어 넣은 것이 없던 자리에서 시작한다.
    /// 프로젝트의 방과 메모 하나는 그 목록 위에 놓여, 뒤로 가면 목록이 나온다.
    public func stand(_ place: Place) {
        switch place {
        case .room: lay(place, on: .projects)
        case .memo: lay(place, on: .memos)
        case _ where Self.root(place) != nil: go(place)
        default:
            stacks[tab] = []
            extra = place
        }
    }

    /// 밖에서 열라고 한 화면. 밀어 넣어 둔 것을 모두 빼고 그 하나만 연다. 큰 자리는 제자리에 놓는다.
    public func land(_ place: Place) {
        switch place {
        case .auto, .made, .room, .memo: stand(place)
        default:
            // 보고 있던 그 화면이면 다시 밀려 들어오지 않는다
            stacks[tab] = self[tab].last.map { $0.isSame(as: place) ? [$0] : [] } ?? []
            go(place)
        }
    }

    private func lay(_ place: Place, on root: Tab) {
        // 찾아서 들어갔으면 떠나온 탭에 찾기 화면이 남지 않는다
        if self[tab].last == .search { _ = stacks[tab]?.popLast() }
        if case .room(let name, _) = place { entered = Entered(room: name, turn: (entered?.turn ?? 0) + 1) }
        tab = root
        stacks[root] = [place]
    }

    public func go(_ place: Place) {
        if let root = Self.root(place) {
            tab = root
            stacks[root] = []
            return
        }
        if place == extra { return stacks[tab] = [] }
        var stack = self[tab]
        if case .newThread = stack.last, place.thread != nil {
            // 첫 말이 스레드가 됐다. 돌아가면 빈 새 스레드가 아니라 떠나온 목록이다
            stack.removeLast()
        }
        if let seen = stack.lastIndex(where: { $0.isSame(as: place) }) {
            stack.removeSubrange((seen + 1)...)
            // 그 화면이 이미 있으면 되돌아간다. 다른 말까지 내려가야 할 때만 새로 연다
            if place != stack[seen], place.points { stack[seen] = place }
        } else {
            stack.append(place)
        }
        stacks[tab] = stack
    }

    public func back() { _ = stacks[tab]?.popLast() }

    /// 탭을 옮기거나 화면이 드나들 때마다 바뀐다. 그때 손끝에 톡 한 번.
    public var step: String { "\(tab.rawValue) \(self[tab].count)" }

    private func keep() {
        guard let kept else { return }
        var now = ["tab": [tab.rawValue]]
        for (tab, places) in stacks {
            // 주소가 없는 자리(결과 파일)부터는 남기지 않는다
            now[tab.rawValue] = places.prefix { $0.url != nil }.compactMap { $0.url?.absoluteString }
        }
        kept.set(now, forKey: name)
    }

    private static func root(_ place: Place) -> Tab? {
        switch place {
        case .home: .home
        case .memos: .memos
        case .bench: .bench
        case .projects: .projects
        default: nil
        }
    }
}

private nonisolated extension Place {
    /// 어느 줄까지 내려가 있는지만 다르면 같은 화면이다. 설정의 한 겹 아래 쪽은 따로 쌓인다.
    func isSame(as other: Place) -> Bool {
        switch (self, other) {
        case (.thread(let a, _), .thread(let b, _)): a == b
        case (.settings(let a, _), .settings(let b, _)): a == b && settingInner == other.settingInner
        default: self == other
        }
    }

    var points: Bool {
        switch self {
        case .thread(_, let at), .settings(_, let at): at != nil && settingInner == nil
        default: false
        }
    }
}
