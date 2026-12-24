import SwiftUI

/// 시스템의 메뉴에 들어가는 줄들. 적는 법은 `MenuList` 와 같다.
/// 길게 누르기, 오른쪽 누르기, 아이폰 위 막대의 단추처럼 시스템이 띄우는 자리에 쓴다.
public struct MenuLines: View {
    private let groups: [[MenuItem]]

    public init(_ groups: [[MenuItem]]) { self.groups = groups.filter { !$0.isEmpty } }

    public var body: some View {
        ForEach(groups.indices, id: \.self) { index in
            Section { ForEach(groups[index]) { line($0) } }
        }
    }

    @ViewBuilder private func line(_ item: MenuItem) -> some View {
        if !item.under.isEmpty {
            Menu { MenuLines(item.under) } label: { face(item) }
        } else if let again = item.again {
            // 되돌릴 수 없는 일은 한 겹 더 들어가서 고른다
            Menu { Section(again) { Button(item.title, action: item.action) } } label: { face(item) }
        } else if item.chosen {
            Toggle(isOn: Binding(get: { true }, set: { _ in item.action() })) { face(item) }
        } else {
            Button(role: item.isDanger ? .destructive : nil, action: item.action) { face(item) }
        }
    }

    @ViewBuilder private func face(_ item: MenuItem) -> some View {
        if let icon = item.icon { Label(item.title, systemImage: icon.system) } else { Text(item.title) }
        if let sub = item.sub { Text(sub) }
    }
}

public extension View {
    /// 목록의 줄에 바탕을 깔아 둔다. 메뉴가 길면 아이폰이 길게 누른 줄을 들어 옮기는데, 바탕이 없으면 밑의 글과 겹쳐 보인다.
    func liftedRow() -> some View { background(isMac || !Novel.menus.isIn ? .clear : Tone.page) }

    /// 길게 누르거나(아이폰) 오른쪽으로 누르면(Mac) 뜨는 메뉴. 열 때 한 번만 만든다.
    /// note 는 메뉴의 맨 위에 흐리게 적는 한 줄(정확한 시각처럼 늘 보일 것은 아닌 것).
    func heldMenu(note: String? = nil, _ groups: @escaping () -> [[MenuItem]]) -> some View {
        contextMenu {
            if let note {
                Text(note)
                Divider()
            }
            MenuLines(groups())
        }
    }
}

private extension Icon {
    /// 시스템의 메뉴는 직접 그린 그림을 받지 않는다. 뜻이 같은 시스템 그림으로 바꾼다.
    var system: String {
        switch self {
        case .plop: "drop"
        case .work: "rectangle.stack"
        case .menu: "line.3.horizontal"
        case .folder: "folder"
        case .shield: "shield"
        default: rawValue
        }
    }
}
