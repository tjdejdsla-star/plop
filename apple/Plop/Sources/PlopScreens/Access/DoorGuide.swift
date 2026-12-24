#if os(macOS)
import AppKit
import PlopData
import PlopDesign
import PlopStore
import SwiftUI

/// 권한을 받는 프로그램. plop 의 본체이고, 앱 안에 들어 있으면 그 앱이다.
struct Keyholder: Equatable {
    let url: URL

    /// 이 Mac 에서 도는 본체가 아니면 nil.
    init?(_ access: Access?) {
        guard let pid = access?.pid, pid > 1 else { return nil }
        var room = [UInt8](repeating: 0, count: 4096)
        guard proc_pidpath(pid_t(pid), &room, UInt32(room.count)) > 0, let path = String(bytes: room.prefix { $0 != 0 }, encoding: .utf8) else { return nil }
        let program = URL(filePath: path).resolvingSymlinksInPath()
        guard FileManager.default.isExecutableFile(atPath: program.path(percentEncoded: false)) else { return nil }
        var up = program
        while up.pathComponents.count > 1, up.pathExtension != "app" { up.deleteLastPathComponent() }
        url = up.pathExtension == "app" ? up : program
    }

    var isApp: Bool { url.pathExtension == "app" }
    var name: String { isApp ? url.deletingPathExtension().lastPathComponent : url.lastPathComponent }
    var path: String { url.path(percentEncoded: false) }
}

/// "Mac 접근 권한". 시스템 설정 옆에 떠 있는 세 걸음: 열고, 켜고, 확인한다. 목록에 plop 이 없으면 여기서 끌어다 놓는다.
public final class DoorGuide: NSObject, NSWindowDelegate {
    private static var now: DoorGuide?
    private let panel: NSPanel

    public static func show(_ plop: Plop) {
        let guide = now ?? DoorGuide(plop)
        now = guide
        guide.panel.makeKeyAndOrderFront(nil)
    }

    private init(_ plop: Plop) {
        let room = NSScreen.main?.visibleFrame ?? CGRect(x: 0, y: 0, width: 1100, height: 740)
        let size = CGSize(width: min(352, room.width - 24), height: min(555, room.height - 58))
        let frame = CGRect(x: room.maxX - size.width - 18, y: room.midY - size.height / 2, width: size.width, height: size.height)
        panel = NSPanel(contentRect: frame, styleMask: [.titled, .closable, .utilityWindow, .fullSizeContentView], backing: .buffered, defer: false)
        super.init()
        panel.title = say("Mac 접근 권한 안내")
        panel.titlebarAppearsTransparent = true
        panel.titleVisibility = .hidden
        panel.isFloatingPanel = true
        panel.level = .floating
        panel.hidesOnDeactivate = false
        panel.isReleasedWhenClosed = false
        panel.collectionBehavior = [.moveToActiveSpace, .fullScreenAuxiliary]
        panel.delegate = self
        panel.contentView = NSHostingView(rootView: DoorSteps(plop: plop) { [weak panel] in panel?.close() })
        panel.setFrame(frame, display: true)
    }

    public func windowWillClose(_ note: Notification) { if Self.now === self { Self.now = nil } }
}

/// 떠 있는 판의 속.
public struct DoorSteps: View {
    private let plop: Plop
    private let close: () -> Void
    @State private var pane = Pane.files
    @State private var isOpened = false
    /// 열어 달라고 했는데 열리지 않았다. 사람이 찾아갈 길을 적어 준다.
    @State private var isShut = false
    @State private var isLooking = false
    @Environment(\.openURL) private var open
    @Environment(\.accessibilityReduceMotion) private var isCalm

    private enum Pane: CaseIterable { case files, accessibility, screen, automation, disk }

    public init(plop: Plop, close: @escaping () -> Void) {
        self.plop = plop
        self.close = close
    }

    public var body: some View {
        let access = plop.settings.access.value, holder = Keyholder(access)
        VStack(alignment: .leading, spacing: 13) {
            HStack {
                Text(say("Mac 접근 권한")).font(.system(size: 17, weight: .semibold)).accessibilityAddTraits(.isHeader)
                Spacer()
                Menu {
                    ForEach(Pane.allCases, id: \.self) { one in
                        if one == .disk { Divider() }
                        Button(name(one, access)) { (pane, isOpened, isShut) = (one, false, false) }
                    }
                } label: {
                    Text(name(pane, access)).font(.system(size: 13, weight: .medium))
                }
                .fixedSize()
                .menuStyle(.borderlessButton)
                .accessibilityLabel(say("권한 선택, \(name(pane, access))"))
            }
            Text(purpose).font(.system(size: 13)).foregroundStyle(.secondary).lineSpacing(3).fixedSize(horizontal: false, vertical: true)
            ScrollView {
                VStack(alignment: .leading, spacing: 7) {
                    step(1, say("개인정보 보호 및 보안 → \(name(pane, access))"), access) {
                        Button(say("시스템 설정 열기"), action: openSettings).buttonStyle(.borderedProminent).controlSize(.large).tint(.blue)
                    }
                    step(2, turnOn(access, holder), access) { if let holder { drag(holder, isDone: isOn(access)) } }
                    step(3, isOn(access) ? say("권한 확인됨") : say("plop에서 다시 확인"), access) {
                        Text(hint(access, holder)).font(.system(size: 12)).foregroundStyle(.secondary).lineSpacing(2)
                    }
                    if let trouble = trouble(access) { Text(trouble).font(.system(size: 12)).foregroundStyle(.orange) }
                }
                .frame(maxWidth: .infinity, alignment: .leading)
            }
            .scrollBounceBehavior(.basedOnSize)
            HStack {
                Button(say("다시 확인"), systemImage: "arrow.clockwise", action: look).disabled(isLooking).buttonStyle(.plain).foregroundStyle(.secondary)
                Spacer()
                Button(isOn(access) ? say("완료") : say("닫기"), action: close).controlSize(.large).keyboardShortcut(.cancelAction)
            }
        }
        .padding(.top, 30)
        .padding([.horizontal, .bottom], 17)
        .background(Color(nsColor: .windowBackgroundColor))
        .animation(isCalm ? nil : .easeInOut(duration: 0.18), value: at(access))
        .task {
            while !Task.isCancelled {
                await plop.settings.access.reload()
                try? await Task.sleep(for: .seconds(3))
            }
        }
    }

    // MARK: 걸음

    /// 지금 할 걸음.
    private func at(_ access: Access?) -> Int { isOn(access) ? 3 : isOpened ? 2 : 1 }

    private func step<More: View>(_ number: Int, _ words: String, _ access: Access?, @ViewBuilder _ more: () -> More) -> some View {
        let isNow = number == at(access), isDone = number < at(access) || isOn(access)
        return HStack(alignment: .top, spacing: 10) {
            ZStack {
                Circle().fill(isNow ? Color.blue : Color.secondary.opacity(0.12))
                if isDone { Image(systemName: "checkmark").font(.system(size: 10, weight: .bold)) } else { Text(number, format: .number).font(.system(size: 12, weight: .semibold)) }
            }
            .frame(width: 22, height: 22)
            .foregroundStyle(isNow ? Color.white : Color.primary)
            VStack(alignment: .leading, spacing: 9) {
                Text(words).font(.system(size: 13.5, weight: .medium)).lineSpacing(2).fixedSize(horizontal: false, vertical: true)
                more()
            }
            .frame(maxWidth: .infinity, alignment: .leading)
        }
        .padding(12)
        .background(isNow ? Color.blue.opacity(0.11) : Color.primary.opacity(0.035), in: RoundedRectangle(cornerRadius: 14))
        .accessibilityElement(children: .contain)
        .accessibilityLabel(isNow ? say("\(number)단계, 현재 단계") : say("\(number)단계"))
    }

    /// 목록으로 끌어다 놓는 프로그램.
    @ViewBuilder private func drag(_ holder: Keyholder, isDone: Bool) -> some View {
        Text((holder.path as NSString).abbreviatingWithTildeInPath).font(.system(size: 11.5)).foregroundStyle(.secondary).textSelection(.enabled)
            .fixedSize(horizontal: false, vertical: true)
        if !isDone, [.accessibility, .screen, .disk].contains(pane) {
            HStack(spacing: 10) {
                Image(nsImage: NSWorkspace.shared.icon(forFile: holder.path)).resizable().scaledToFit().frame(width: 38, height: 38)
                VStack(alignment: .leading, spacing: 4) {
                    Text(holder.name).fontWeight(.semibold).lineLimit(1)
                    Text(say("목록으로 드래그")).font(.system(size: 11.5)).foregroundStyle(.secondary)
                }
                Spacer(minLength: 1)
                Image(systemName: "hand.draw").foregroundStyle(.secondary)
            }
            .padding(9)
            .background(.background, in: RoundedRectangle(cornerRadius: 10))
            .contentShape(Rectangle())
            .onDrag { NSItemProvider(object: holder.url as NSURL) }
            .help(holder.path)
            Button(say("Finder에서 보기")) { NSWorkspace.shared.activateFileViewerSelecting([holder.url]) }.buttonStyle(.link)
        }
    }

    // MARK: 하는 일

    private func openSettings() {
        if let door {
            Task {
                isOpened = await plop.open(access: door).value
                isShut = !isOpened
            }
        } else if let page = URL(string: "x-apple.systempreferences:com.apple.preference.security?Privacy_AllFiles") {
            open(page)
            isOpened = true
        }
    }

    private func look() {
        isLooking = true
        Task {
            await plop.settings.access.reload()
            isLooking = false
        }
    }

    // MARK: 말

    private var door: Access.Door? {
        switch pane {
        case .files: .files
        case .accessibility: .accessibility
        case .screen: .screen
        case .automation: .automation
        case .disk: nil
        }
    }

    /// 여기서 켜졌는지 알 수 있는 것은 둘뿐이다. 폴더와 자동화는 허용한 뒤에도 폴더와 앱마다 다르다.
    private func isOn(_ access: Access?) -> Bool {
        switch pane {
        case .accessibility, .screen: door.flatMap { access?.isOpen($0) } == true
        case .files, .automation, .disk: false
        }
    }

    private func name(_ pane: Pane, _ access: Access?) -> String {
        switch pane {
        case .files: say("파일 및 폴더")
        case .accessibility: access?.pressName ?? say("손쉬운 사용")
        case .screen: say("화면 기록")
        case .automation: say("자동화")
        case .disk: say("전체 디스크 접근")
        }
    }

    private var purpose: String {
        switch pane {
        case .files: say("문서·다운로드 등 선택한 폴더에 접근")
        case .accessibility: say("다른 앱의 버튼 클릭과 키보드 입력")
        case .screen: say("화면 확인 시 다른 창의 내용도 보일 수 있습니다.")
        case .automation: say("Finder·메모 등 앱별 제어")
        case .disk: say("메일·메시지 등 보호된 데이터까지 허용됩니다. 일반 폴더 작업에는 필요 없습니다.")
        }
    }

    private func turnOn(_ access: Access?, _ holder: Keyholder?) -> String {
        guard let name = holder?.name else { return access == nil ? say("실행 앱 확인 중") : say("plop 서버 위치 확인 필요") }
        switch pane {
        case .files: return say("‘\(name)’에서 작업 폴더만 켜세요. 목록에 없으면 먼저 그 폴더를 여세요.")
        case .automation: return say("‘\(name)’을 펼쳐 필요한 앱만 켜세요.")
        case .accessibility where access?.isByHand == true && !isOn(access): return say("아래 + 로 ‘\(name)’ 추가 후, 다룰 앱을 고르세요.")
        case .accessibility, .screen, .disk: return isOn(access) ? say("‘\(name)’ 허용됨") : say("‘\(name)’을 켜세요. 목록에 없으면 아래 아이콘을 끌어 놓으세요.")
        }
    }

    private func trouble(_ access: Access?) -> String? {
        if plop.reach == .away { return say("이 Mac의 plop 서버에 연결하세요.") }
        return isShut ? say("시스템 설정 → 개인정보 보호 및 보안 → \(name(pane, access))") : nil
    }

    private func hint(_ access: Access?, _ holder: Keyholder?) -> String {
        switch pane {
        case .files: return say("허용 후 채팅에서 폴더를 다시 검색하세요.")
        case .automation: return say("접근 요청 후 목록에 표시됩니다.")
        case .accessibility, .screen, .disk:
            if isOn(access) { return say("같은 설정에서 해제할 수 있습니다.") }
            if holder?.isApp == false { return say("같은 이름이면 경로를 확인하세요. 인식되지 않으면 서버를 다시 여세요.") }
            return say("앱을 다시 열기 전에 작업을 저장하세요.")
        }
    }
}
#endif
