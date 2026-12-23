import SwiftUI

/// 프로젝트 목록.
public struct ProjectsView: View {
    public init() {}

    public var body: some View { Later("프로젝트") }
}

/// 프로젝트 하나의 말과 스레드.
public struct RoomView: View {
    private let name: String

    public init(_ name: String) {
        self.name = name
    }

    public var body: some View { Later("프로젝트 방") }
}
