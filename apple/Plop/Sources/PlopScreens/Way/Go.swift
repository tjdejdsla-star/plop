import SwiftUI

/// 다른 화면을 여는 손. 앱의 틀이 넣어 준다.
public nonisolated struct Go: Sendable {
    private let run: @MainActor (Place) -> Void

    public init(_ run: @escaping @MainActor (Place) -> Void) { self.run = run }

    @MainActor public func callAsFunction(_ place: Place) { run(place) }
}

/// 지금 화면을 나가는 손.
public nonisolated struct Leave: Sendable {
    fileprivate let run: @MainActor () -> Void

    public init(_ run: @escaping @MainActor () -> Void) { self.run = run }

    @MainActor public func callAsFunction() { run() }
}

/// 서랍을 여는 손(아이폰).
public nonisolated struct OpenDrawer: Sendable {
    fileprivate let run: @MainActor () -> Void

    public init(_ run: @escaping @MainActor () -> Void) { self.run = run }

    @MainActor public func callAsFunction() { run() }
}

public extension EnvironmentValues {
    @Entry var go = Go { _ in }
    /// 돌아갈 데가 없으면(Mac 의 붙박이 칸, 첫 화면) nil. `HeadBar` 의 뒤로 단추는 이것이 있을 때만 보인다.
    @Entry var leave: Leave?
    /// 아이폰의 첫 화면들에만 있다. 위 막대 왼쪽에 서랍 단추가 놓인다.
    @Entry var openDrawer: OpenDrawer?
    /// 서랍에서 고른 화면을 그 자리에 놓는 손. 밀려 들어오지 않고, 서랍이 물러나면 이미 거기에 있다.
    @Entry var stand = Go { _ in }
    /// 이름을 눌러 들어간 프로젝트(`Paths.entered`).
    @Entry var entered: Paths.Entered?
    /// 이은 컴퓨터 없이 지어낸 자료를 둘러보는 중.
    @Entry var isTour = false
    /// 둘러보기를 끝내고 첫 장면으로 돌아가는 손. 둘러보는 중에만 있다.
    @Entry var endTour: Leave?
}
