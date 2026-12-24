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
}
