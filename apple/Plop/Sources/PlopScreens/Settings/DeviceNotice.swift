import PlopData
import PlopDesign
import PlopStore
import SwiftUI
import UserNotifications

/// 이 기기가 알림을 받는지, 무엇을 받는지.
struct DeviceNotice: View {
    @State private var state: Permit?
    @State private var take: Notice.Take?
    @State private var isAsked = false
    @Environment(Plop.self) private var plop
    @Environment(Links.self) private var links: Links?
    @Environment(\.openURL) private var open
    @Environment(\.scenePhase) private var phase

    var body: some View {
        SettingGroup(Self.here) {
            #if os(macOS)
            // Mac 은 앱이 스스로 알려서 고를 것이 없다
            Row(say("시스템 알림"), sub: state == .off || state == .unasked ? say("이 Mac에서 알림이 꺼져 있어요") : nil) { EmptyView() } tail: {
                if state == .unasked {
                    GlassButton(say("켜기"), nil, .main, size: .small) { Task { state = await Permit.ask() } }
                } else {
                    GlassButton(say("시스템 설정 열기"), size: .small) { Permit.settings.map { open($0) } }
                }
            }
            #else
            switch state {
            case .on: taking
            case .off: line(say("알림이 꺼져 있어요")) { GlassButton(say("설정 열기"), nil, .main, size: .small) { Permit.settings.map { open($0) } } }
            case .unasked: line(say("알림이 꺼져 있어요")) { GlassButton(say("켜기"), nil, .main, size: .small) { Task { state = await Permit.ask() } } }
            case nil: line(say("알림 권한 확인 중…")) { PlopDesign.Mark.running }
            }
            #endif
        }
        .here("device")
        .animation(Move.small, value: state)
        // 시스템 설정에서 바꾸고 돌아오면 바로 맞춘다
        .task(id: phase) { if phase != .background { await look() } }
    }

    private static var here: String {
        #if os(iOS)
        UIDevice.current.userInterfaceIdiom == .pad ? say("이 iPad") : say("이 iPhone")
        #else
        say("이 Mac")
        #endif
    }

    #if os(iOS)
    private func line(_ title: String, @ViewBuilder tail: () -> some View) -> some View { Row(title) { EmptyView() } tail: { tail() } }

    /// 본체에 적힌 이 기기의 몫을 고친다.
    @ViewBuilder private var taking: some View {
        if let take {
            ValueRow(say("받을 알림"), Binding { take } set: { set($0) }, Notice.Take.allCases.map { Choice($0, $0.name) })
        } else if device == nil {
            line(say("알림을 받을 기기 등록 대기 중")) { again(say("다시 확인")) }
        } else if isAsked {
            line(say("수신 범위를 확인할 수 없어요")) { again(say("다시 시도")) }
        } else {
            line(say("수신 범위 확인 중…")) { PlopDesign.Mark.running }
        }
    }

    private func again(_ words: String) -> some View {
        GlassButton(words, size: .small) {
            isAsked = false
            Task { await look() }
        }
    }

    private func set(_ new: Notice.Take) {
        guard let device else { return }
        let old = take
        take = new
        Task { if await plop.set(take: new, of: device) == nil { take = old } }
    }
    #endif

    private var device: String? { links?.pushName }

    private func look() async {
        state = await Permit.now()
        guard state == .on, let device else { return }
        take = await plop.take(of: device)
        isAsked = true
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
