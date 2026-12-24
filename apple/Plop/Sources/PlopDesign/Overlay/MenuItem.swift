import Foundation

/// 시스템 메뉴의 한 줄. `MenuLines` 가 그린다.
public struct MenuItem: Identifiable {
    public let id = UUID()
    let title: String
    let icon: Icon?
    let sub: String?
    let chosen: Bool
    let again: String?
    let isDanger: Bool
    let under: [[MenuItem]]
    let action: () -> Void

    /// again 은 되돌릴 수 없는 일에만. 누르면 그 줄이 물음으로 바뀌어 한 번 더 묻는다.
    /// isDanger 는 지우는 일. 시스템의 메뉴가 그 색으로 그린다.
    public init(
        _ title: String, _ icon: Icon? = nil, sub: String? = nil, chosen: Bool = false,
        again: String? = nil, isDanger: Bool = false, action: @escaping () -> Void
    ) {
        self.title = title
        self.icon = icon
        self.sub = sub
        self.chosen = chosen
        self.again = again
        self.isDanger = isDanger
        self.action = action
        under = []
    }

    /// 한 겹 더 들어가서 고르는 줄.
    public init(_ title: String, _ icon: Icon? = nil, sub: String? = nil, under: [[MenuItem]]) {
        self.title = title
        self.icon = icon
        self.sub = sub
        self.under = under.filter { !$0.isEmpty }
        (again, chosen, isDanger, action) = (nil, false, false, {})
    }
}
