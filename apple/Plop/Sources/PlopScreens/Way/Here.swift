import SwiftUI

public extension EnvironmentValues {
    /// 지금 가운데에 열려 있는 화면. 왼쪽 목록은 이것과 같은 줄을 고른 것으로 보인다.
    /// Mac 의 틀이 `.environment(\.here, place)` 로 넣고, 아이폰은 목록과 화면이 따로라 비워 둔다.
    @Entry var here: Place?
}

public extension Place {
    /// 스레드라면 그 번호. 어느 말까지 내려가 있는지는 상관없다.
    var thread: Int? { if case .thread(let id, _) = self { id } else { nil } }
}
