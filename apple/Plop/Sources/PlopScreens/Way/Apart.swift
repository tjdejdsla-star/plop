import SwiftUI

public extension EnvironmentValues {
    /// 스레드를 새 창에서 여는 손. 창이 여럿인 Mac 의 틀이 넣고, 아이폰은 비워 둔다. 있을 때만 메뉴에 "새 창에서 열기"가 보인다.
    @Entry var apart: Go?
}
