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
        if let icon = item.icon { Label { Text(item.title) } icon: { icon.menuImage } } else { Text(item.title) }
        if let sub = item.sub { Text(sub) }
    }
}

/// 시스템의 메뉴에서 여럿 가운데 하나를 고르는 줄. 고른 것에 체크가 붙고, `sub` 는 이름 아래의 작은 글이다.
public struct MenuPick: View {
    private let title: String
    private let icon: Icon?
    private let sub: String?
    private let chosen: Bool
    private let action: () -> Void

    public init(_ title: String, _ icon: Icon? = nil, sub: String? = nil, chosen: Bool, action: @escaping () -> Void) {
        self.title = title
        self.icon = icon
        self.sub = sub
        self.chosen = chosen
        self.action = action
    }

    public var body: some View {
        Toggle(isOn: Binding(get: { chosen }, set: { _ in action() })) {
            Text(title)
            if let sub { Text(sub) }
            if let icon { icon.menuImage }
        }
    }
}

public extension View {
    /// 목록의 줄에 바탕을 깔아 둔다. 메뉴가 길면 아이폰이 길게 누른 줄을 들어 옮기는데, 바탕이 없으면 밑의 글과 겹쳐 보인다.
    func liftedRow() -> some View { background(isMac ? .clear : Tone.page) }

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

public extension Icon {
    /// 시스템의 메뉴에 들어가는 그림. 메뉴는 화면에 그리는 뷰를 받지 않아, 방패처럼 직접 그린 것은 그림 한 장으로 바꿔 준다.
    var menuImage: Image {
        switch self {
        case .plop: Image(systemName: "drop")
        case .work: Image(systemName: "rectangle.stack")
        case .menu: Image(systemName: "line.3.horizontal")
        case .folder: Image(systemName: "folder")
        case .shield: Vector.shield.image(18)
        default: Image(systemName: rawValue)
        }
    }
}
