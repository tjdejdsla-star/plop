import SwiftUI

/// 담아 둔 것들.
public struct MemosView: View {
    public init() {}

    public var body: some View { Later("메모") }
}

/// 메모 하나.
public struct MemoView: View {
    private let id: Int

    public init(_ id: Int) {
        self.id = id
    }

    public var body: some View { Later("메모") }
}

/// 내게 맞춰 찾아 둔 것.
public struct TipsView: View {
    public init() {}

    public var body: some View { Later("제안") }
}
