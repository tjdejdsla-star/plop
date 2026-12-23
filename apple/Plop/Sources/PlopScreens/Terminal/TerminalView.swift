import SwiftUI

/// 작업 폴더의 터미널.
public struct TerminalView: View {
    private let id: String

    public init(_ id: String) {
        self.id = id
    }

    public var body: some View { Later("터미널") }
}
