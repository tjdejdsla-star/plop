import SwiftUI

/// 그 일이 바꾼 것과 합치기, 올리기.
public struct ChangesView: View {
    private let job: Int

    public init(job: Int) {
        self.job = job
    }

    public var body: some View { Later("변경") }
}
