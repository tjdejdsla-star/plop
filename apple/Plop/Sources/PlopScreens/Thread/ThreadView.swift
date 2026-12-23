import SwiftUI

/// 스레드 하나: 말, 과정, 결과가 차례대로.
public struct ThreadView: View {
    private let id: Int
    private let at: String?

    public init(_ id: Int, at: String? = nil) {
        self.id = id
        self.at = at
    }

    public var body: some View { Later("스레드") }
}

/// 첫 말을 쓰는 자리.
public struct NewThreadView: View {
    private let project: String?

    public init(project: String? = nil) {
        self.project = project
    }

    public var body: some View { Later("새 스레드") }
}
