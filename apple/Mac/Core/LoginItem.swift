import ServiceManagement

/// 로그인하면 plop 도 함께 켠다. 본체는 따로 켜지지만, 메뉴 막대와 이 Mac 의 알림은 앱이 떠 있어야 나온다.
enum LoginItem {
    static var isOn: Bool { SMAppService.mainApp.status == .enabled }

    static func turn(on: Bool) throws { if on { try SMAppService.mainApp.register() } else { try SMAppService.mainApp.unregister() } }
}
