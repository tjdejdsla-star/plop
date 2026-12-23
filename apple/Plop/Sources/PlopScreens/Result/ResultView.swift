import PlopData
import SwiftUI

/// 결과 한 장: 글, 파일, 다음 단추.
public struct ResultView: View {
    private let job: Int

    public init(job: Int) {
        self.job = job
    }

    public var body: some View { Later("결과") }
}

/// 결과 파일 하나를 크게.
public struct ShowView: View {
    private let show: Show

    public init(_ show: Show) {
        self.show = show
    }

    public var body: some View { Later("미리보기") }
}
