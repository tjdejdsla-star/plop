import SwiftUI

extension Changes {
    /// 코드 사이에 끼우는 화면의 것. 비워 둔 자리는 아무것도 바꾸지 않는다.
    public struct Slots {
        /// 파일들 위와 아래에서 함께 구르는 것
        public var top: AnyView?
        public var bottom: AnyView?
        /// 파일마다 접힌 채로 시작한다
        public var startsClosed = false
        /// 접힌 파일들을 화면이 쥔다(모두 펼치기). nil 이면 처음 모습
        public var closed: Binding<Set<Int>?>?
        /// 파일 이름 줄의 오른쪽 끝
        public var file: ((Patch.File) -> AnyView?)?
        /// 뭉치 위의 띠
        public var hunk: ((Patch.File, Patch.Hunk) -> AnyView?)?
        /// 줄 바로 아래
        public var line: ((Patch.File, Patch.Line) -> AnyView?)?
        /// 줄을 고르면 그 아래에 바로 나오는 것. 닫을 때 두 번째 것을 부른다
        public var compose: ((Choice, @escaping () -> Void) -> AnyView)?

        public init() {}

        var isPlain: Bool { top == nil && bottom == nil }
    }
}
