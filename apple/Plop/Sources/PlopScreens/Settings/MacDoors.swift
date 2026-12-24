import PlopData
import PlopDesign
import PlopStore
import SwiftUI

/// macOS 가 plop 에 열어 준 것. 이 Mac 앞에서만 보인다.
struct MacDoors: View {
    @Environment(Plop.self) private var plop
    @Environment(\.openURL) private var open
    @Environment(\.scenePhase) private var phase

    var body: some View {
        SettingLoaded(plop.settings.access) { access in
            SettingGroup(say("macOS 가 묻는 권한"), hint: say("필요한 일이 있을 때만 켜면 돼요. 켠 뒤에도 안 되면 plop 을 껐다 켜 주세요.")) {
                DoorRow(access.pressName ?? say("손쉬운 사용"), say("AI 가 앱을 대신 누르고 글자를 넣어요"), isOn: access.canPress, .accessibility)
                DoorRow(say("화면 기록"), say("AI 가 화면을 보고, 폰에서 Mac 화면을 봐요"), isOn: access.canSee, .screen)
                DoorRow(say("파일과 폴더"), say("데스크탑, 문서, 다운로드 폴더의 파일을 다뤄요"), isOn: access.canRead, .files)
                DoorRow(say("자동화"), say("다른 앱에 일을 시켜요. 앱마다 처음 쓸 때 macOS 가 물어요"), isOn: nil, .automation)
                LongRow(say("전체 디스크 접근"), say("메일이나 백업처럼 macOS 가 감춘 폴더까지 읽어요")) {
                    GlassButton(say("열기"), size: .small) { URL(string: Self.disk).map { open($0) } }
                }
            } tail: {
                GlassButton(.retry, say("다시 확인"), size: .small) { plop.settings.access.refresh() }
            }
        }
        // 시스템 설정에서 켜고 돌아오면 바로 맞춘다
        .onChange(of: phase) { if phase == .active { plop.settings.access.refresh() } }
    }

    private static let disk = "x-apple.systempreferences:com.apple.preference.security?Privacy_AllFiles"
}

extension EnvironmentValues {
    /// 켜졌는지 알아냈는지. 그 전에는 줄의 오른쪽을 비워 둔다.
    @Entry var isDoorKnown = true
}

struct DoorRow: View {
    let title: String
    let about: String
    /// 알 수 없으면 nil.
    let isOn: Bool?
    let door: Access.Door
    @Environment(Plop.self) private var plop
    @Environment(\.go) private var go
    @Environment(\.isDoorKnown) private var isKnown

    init(_ title: String, _ about: String, isOn: Bool?, _ door: Access.Door) {
        self.title = title
        self.about = about
        self.isOn = isOn
        self.door = door
    }

    var body: some View {
        Row(title, sub: about) { EmptyView() } tail: { if isKnown { state } }
        .here(door.rawValue)
        #if os(macOS)
        .here(Self.on(door), words: say("켜졌어요"))
        #endif
    }

    @ViewBuilder private var state: some View {
        if isOn == true {
            HStack(spacing: 6) {
                Glyph(.check, 11, .semibold)
                Text(say("켜짐")).type(.sub)
            }
            .foregroundStyle(Tone.faint)
        } else {
            let act = isOn == nil ? say("열기") : say("켜기")
            GlassButton(act, nil, isOn == nil ? .plain : .main, size: .small, action: open).accessibilityLabel("\(title), \(act)")
        }
    }

    #if os(macOS)
    /// 켜지면 이 줄로 돌아와 켜졌다고 말한다.
    private func open() { DoorLight.show(door, plop) { [go, door] in go(.settings(.mac, at: Self.on(door))) } }
    private static func on(_ door: Access.Door) -> String { "\(door.rawValue)-on" }
    #else
    private func open() { plop.open(access: door) }
    #endif
}
