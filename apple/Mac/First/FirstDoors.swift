import PlopData
import PlopDesign
import PlopScreens
import PlopStore
import SwiftUI

/// macOS 가 막아 둔 것 가운데 자주 쓰는 셋. 왜 필요한지 말하고, 여는 단추를 두고, 켜지면 스스로 안다.
struct FirstDoors: View {
    let plop: Plop
    let next: () -> Void
    /// 방금 시스템 설정을 연 것. 켜지는지 잠깐 지켜본다.
    @State private var asked: Access.Door?

    var body: some View {
        let access = plop.settings.access.value
        let isDone = access.map { access in Self.doors.allSatisfy { access.isOpen($0) } } ?? false
        StartScene(say("필요할 때 쓰게 열어 둘까요?"), sub: say("지금 켜지 않아도 돼요. 필요한 일이 생기면 그때 다시 물어요")) {
            StartMark(.shield)
        } middle: {
            Rows {
                ForEach(Self.doors, id: \.self) { door in
                    Row(name(door, access), sub: asked == door ? say("목록에서 plop 을 켜 주세요. 없으면 + 로 더해요") : Self.why(door)) {} tail: {
                        if access?.isOpen(door) == true {
                            Glyph(.check, 14, .semibold).foregroundStyle(Tone.strong).accessibilityLabel(say("켜짐"))
                        } else {
                            GlassButton(say("켜기"), size: .small) { open(door) }.accessibilityLabel("\(name(door, access)), \(say("켜기"))")
                        }
                    }
                }
            }
        } acts: {
            GlassButton(isDone ? say("다음") : say("나중에"), nil, isDone ? .main : .plain, size: .big, wide: true, action: next)
        }
        .task { await plop.settings.access.watch() }
        .task(id: asked) { await follow() }
    }

    private static let doors: [Access.Door] = [.files, .accessibility, .screen]

    private func name(_ door: Access.Door, _ access: Access?) -> String {
        switch door {
        case .accessibility: access?.pressName ?? say("손쉬운 사용")
        case .screen: say("화면 기록")
        case .files: say("파일과 폴더")
        case .automation: say("자동화")
        }
    }

    private static func why(_ door: Access.Door) -> String {
        switch door {
        case .accessibility: say("AI 가 앱을 대신 누르고 글자를 넣을 때")
        case .screen: say("AI 가 화면을 보고, 폰에서 이 Mac 을 볼 때")
        case .files: say("데스크탑, 문서, 다운로드의 파일을 다룰 때")
        case .automation: say("다른 앱에 일을 시킬 때")
        }
    }

    private func open(_ door: Access.Door) {
        asked = door
        plop.open(access: door)
    }

    /// macOS 는 켜졌다고 알려 주지 않는다. 연 뒤 1분 반 동안만 물어본다.
    private func follow() async {
        guard let asked else { return }
        for _ in 0..<90 {
            try? await Task.sleep(for: .seconds(1))
            guard !Task.isCancelled else { return }
            await plop.settings.access.reload()
            if plop.settings.access.value?.isOpen(asked) == true { break }
        }
        self.asked = nil
    }
}

private extension Access {
    func isOpen(_ door: Door) -> Bool {
        switch door {
        case .accessibility: canPress
        case .screen: canSee
        case .files: canRead == true
        case .automation: false
        }
    }
}
