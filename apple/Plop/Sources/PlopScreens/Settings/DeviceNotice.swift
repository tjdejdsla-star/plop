import PlopDesign
import SwiftUI
import UserNotifications

/// 이 기기의 시스템이 plop 의 알림을 띄우게 해 두었는지.
struct DeviceNotice: View {
    @State private var state: Permit?
    @Environment(\.openURL) private var open
    @Environment(\.scenePhase) private var phase

    var body: some View {
        SettingGroup {
            Row(say("이 기기에서 알림 받기"), sub: state == .off ? say("시스템 설정에서 꺼져 있어요") : nil) {} tail: {
                switch state {
                case .on: Text(say("켜짐")).type(.sub).foregroundStyle(Tone.faint)
                case .off: GlassButton(say("설정 열기"), size: .small) { Permit.settings.map { open($0) } }
                case .unasked: GlassButton(say("켜기"), nil, .main, size: .small) { Task { state = await Permit.ask() } }
                case nil: EmptyView()
                }
            }
        }
        .here("device")
        .task { state = await Permit.now() }
        // 시스템 설정에서 바꾸고 돌아오면 바로 맞춘다
        .onChange(of: phase) { if phase == .active { Task { state = await Permit.now() } } }
    }
}

/// 시스템의 알림 허용. `ask` 는 시스템의 물음을 띄우므로 사람이 누를 때만 부른다.
public enum Permit {
    case on, off, unasked

    public static func now() async -> Permit? {
        // 꾸러미 없이 도는 곳(시험)에서 부르면 멈춘다
        guard Bundle.main.bundleIdentifier != nil, Bundle.main.bundleURL.pathExtension == "app" else { return nil }
        let status = await withCheckedContinuation { done in
            UNUserNotificationCenter.current().getNotificationSettings { done.resume(returning: $0.authorizationStatus) }
        }
        return status == .notDetermined ? .unasked : status == .denied ? .off : .on
    }

    public static func ask() async -> Permit? {
        _ = try? await UNUserNotificationCenter.current().requestAuthorization(options: [.alert, .sound, .badge])
        #if os(iOS)
        // 허용을 받았으면 본체가 알림을 보낼 곳을 받아 온다. 받은 것은 앱의 틀이 본체에 알린다
        UIApplication.shared.registerForRemoteNotifications()
        #endif
        return await now()
    }

    static var settings: URL? {
        #if os(iOS)
        URL(string: UIApplication.openNotificationSettingsURLString)
        #else
        URL(string: "x-apple.systempreferences:com.apple.Notifications-Settings.extension")
        #endif
    }
}
