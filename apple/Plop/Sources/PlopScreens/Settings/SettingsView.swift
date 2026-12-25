import PlopDesign
import SwiftUI

/// 설정의 첫 쪽. 좁은 자리에서는 목록, 넓은 자리에서는 목록과 첫 쪽을 나란히.
public struct SettingsView: View {
    @Environment(\.horizontalSizeClass) private var width

    public init() {}

    public var body: some View {
        if width == .compact {
            SettingsHome()
        } else {
            SettingView(.permission)
        }
    }
}

/// 설정의 한 쪽.
public struct SettingView: View {
    private let page: Place.Setting
    private let at: String?

    /// `at` 은 눈앞에 둘 구획이나 줄(`SettingItem` 의 `at`).
    public init(_ page: Place.Setting, at: String? = nil) {
        self.page = page
        self.at = at
    }

    public var body: some View {
        SettingsFrame(.settings(page, at: at)) { chosen.environment(\.settingAt, at).id(at) }
    }

    /// 쪽마다 파일 하나(`Settings/<이름>Page.swift`).
    @ViewBuilder private var chosen: some View {
        switch page {
        case .ai: AIPage()
        case .permission: PermissionPage()
        case .notice: NoticePage()
        case .look: LookPage()
        case .usage: UsagePage()
        case .me: MePage()
        case .tools: ToolsPage()
        case .keys: KeysPage()
        case .phones: PhonesPage()
        case .mac: MacPage()
        case .storage: StoragePage()
        case .report: ReportPage()
        case .update: UpdatePage()
        case .about: AboutPage()
        }
    }
}

/// 설정 안의 화면이 놓이는 자리. 넓으면 왼쪽에 목록을 함께 두고, 좁으면 화면만 보인다.
///
///     SettingsFrame(.trash) { … }
struct SettingsFrame<Page: View>: View {
    private let place: Place
    private let page: Page
    @Environment(\.horizontalSizeClass) private var width
    @Environment(\.leave) private var leave
    @Environment(\.go) private var go
    @Environment(\.isSettingTight) private var isTight

    init(_ place: Place, @ViewBuilder page: () -> Page) {
        self.place = place
        self.page = page()
    }

    var body: some View {
        let parent = place.settingParent
        Group {
            if width == .compact {
                page
            } else if isTight {
                VStack(spacing: 0) {
                    SettingsTop(close: leave)
                    page.frame(maxWidth: .infinity, maxHeight: .infinity).environment(\.leave, parent.map { parent in Leave { go(parent) } })
                }
                .background(Tone.page)
            } else {
                HStack(spacing: 0) {
                    SettingsSide(chosen: place.settingRoot, close: leave).frame(width: 216)
                    // 목록과 나란한 칸에는 쌓인 화면이 없다. 돌아갈 데를 이 쪽이 안다
                    page.frame(maxWidth: .infinity).environment(\.leave, parent.map { parent in Leave { go(parent) } })
                }
            }
        }
        .environment(\.settingBack, place.settingBack ?? say("설정"))
    }
}

public extension EnvironmentValues {
    /// 설정 창이 좁아 왼쪽 목록을 나란히 둘 수 없다.
    @Entry var isSettingTight = false
}

/// 좁은 설정 창의 머리: 왼쪽 목록 대신 메뉴로 쪽을 고른다.
private struct SettingsTop: View {
    let close: Leave?
    @Environment(\.go) private var go

    var body: some View {
        HStack {
            Menu {
                ForEach(SettingShelf.all.flatMap(\.places), id: \.self) { place in Button(place.settingTitle) { go(place) } }
            } label: {
                Label(say("설정 항목"), systemImage: "list.bullet")
            }
            .menuStyle(.button)
            .buttonStyle(.plain)
            .menuIndicator(.hidden)
            .fixedSize()
            Spacer()
            if let close { SheetTool(.close, 14, say("설정 닫기")) { close() } }
        }
        .padding(.horizontal, 16)
        .frame(height: 44)
    }
}
