#if os(macOS)
import SwiftUI

/// 살펴보던 것에 대한 말을 쓰는 칸에 적어 넣는 길. 지금 보이는 쓰는 칸이 어느 것인지는 창이 안다.
///
///     @Environment(\.jot) private var jot
///     jot("작업 #7 · index.html\n", about: 12)
public struct Jot {
    private let put: (String, Int?) -> Void

    public init(_ put: @escaping (String, Int?) -> Void) { self.put = put }

    /// thread 는 살펴보던 것이 난 스레드.
    func callAsFunction(_ words: String, about thread: Int?) { put(words, thread) }
}

public extension EnvironmentValues {
    @Entry var jot = Jot { _, _ in }
}
#endif
