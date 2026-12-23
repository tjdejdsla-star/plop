import PlopData
import PlopDesign
import PlopStore
import SwiftUI

/// 폰이 찍을 QR. 보이는 동안에만 살아 있고, 지나면 스스로 새것으로 바꾸고, 폰이 이어지면 알린다.
/// 컴퓨터의 설정(기기), 첫 실행, 잇기 화면이 함께 쓴다: `PairCode()`
public struct PairCode: View {
    @Environment(Plop.self) private var plop: Plop?
    @State private var code: Pairing?
    @State private var picture: CGImage?
    @State private var joined: String?
    @State private var hasFailed = false
    @State private var isCopied = false
    /// 새 QR 을 달라고 누른 횟수.
    @State private var turn = 0

    public init() {}

    public var body: some View {
        VStack(spacing: Space.large) {
            if let joined {
                StartMark(.check)
                words(say("폰을 이었어요"), say("이제 ‘\(joined)’에서도 맡기고 답할 수 있어요"))
                GlassButton(say("한 대 더 잇기"), .plus) { again() }
            } else {
                square
                words(say("폰의 plop 으로 찍어 주세요"), hint)
                HStack(spacing: Space.small) {
                    GlassButton(isCopied ? say("복사했어요") : say("주소 복사"), .copy) { copy() }.disabled(code == nil)
                    GlassButton(say("새 QR"), .retry) { again() }
                }
            }
        }
        .frame(maxWidth: .infinity)
        .task(id: turn) { await show() }
        .onDisappear { plop?.stopPairing() }
    }

    private var square: some View {
        ZStack {
            // 어두운 화면에서도 QR 은 흰 바탕이라야 카메라가 읽는다
            RoundedRectangle(cornerRadius: Round.large).fill(.white)
            if let picture {
                Image(decorative: picture, scale: 1).interpolation(.none).resizable().padding(Space.large)
                    .accessibilityElement().accessibilityLabel(say("폰으로 찍을 QR"))
            } else if hasFailed {
                Glyph(.info, 26, .light).foregroundStyle(.gray)
            } else {
                ThinkingDots()
            }
        }
        .frame(width: 232, height: 232)
        .overlay { RoundedRectangle(cornerRadius: Round.large).strokeBorder(Tone.line, lineWidth: 0.5) }
    }

    private var hint: String {
        hasFailed ? say("QR 을 만들지 못했어요. 잠시 뒤에 새로 만들어 주세요.") : say("10분 동안 한 번만 쓸 수 있어요")
    }

    private func words(_ title: String, _ sub: String) -> some View {
        VStack(spacing: Space.tight) {
            Text(title).type(.head).foregroundStyle(Tone.strong)
            Text(sub).type(.sub).foregroundStyle(Tone.faint)
        }
        .multilineTextAlignment(.center)
    }

    private func again() {
        (joined, picture, code) = (nil, nil, nil)
        turn += 1
    }

    private func copy() {
        guard let code else { return }
        Sender.copy(code.code)
        isCopied = true
    }

    /// QR 하나를 보이고, 그사이 새로 이어진 폰을 살핀다.
    private func show() async {
        guard let plop else { return hasFailed = true }
        let phones = plop.settings.phones
        await phones.reload()
        let before = Set(phones.value?.phones.map(\.id) ?? [])
        while !Task.isCancelled, joined == nil {
            guard let new = await plop.pair() else { return hasFailed = true }
            (code, picture, hasFailed, isCopied) = (new, QR.draw(new.code), false, false)
            let end = new.until ?? .now + 600
            while !Task.isCancelled, joined == nil, end > .now {
                try? await Task.sleep(for: .seconds(2))
                await phones.reload()
                joined = phones.value?.phones.first { !before.contains($0.id) }?.name
            }
        }
    }
}
