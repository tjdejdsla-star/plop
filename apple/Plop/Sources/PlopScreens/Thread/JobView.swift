import SwiftUI

/// 일 하나를 펼친 것: 단계, 과정, 쓴 양, 기록.
public struct JobView: View {
    private let id: Int

    public init(_ id: Int) {
        self.id = id
    }

    public var body: some View { Later("작업 과정") }
}
