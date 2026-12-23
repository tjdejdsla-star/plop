import SwiftUI

/// 설정의 첫 쪽.
public struct SettingsView: View {
    public init() {}

    public var body: some View { Later("설정") }
}

/// 설정의 한 쪽.
public struct SettingView: View {
    private let page: Place.Setting

    public init(_ page: Place.Setting) {
        self.page = page
    }

    public var body: some View { Later("설정") }
}
