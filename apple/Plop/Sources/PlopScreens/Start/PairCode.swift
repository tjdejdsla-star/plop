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

    /// 설정의 줄 안에 놓일 때 닫는 것. 있으면 그림이 작고 글이 옆에 온다.
    private let close: (() -> Void)?

    public init() { close = nil }
    init(close: @escaping () -> Void) { self.close = close }

    public var body: some View {
        Group {
            if let close { line(close) } else { tall }
        }
        .task(id: turn) { await show() }
        .onDisappear { plop?.stopPairing() }
    }

    private var tall: some View {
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
    }

    private func line(_ close: @escaping () -> Void) -> some View {
        HStack(alignment: .top, spacing: 20) {
            square
            VStack(alignment: .leading, spacing: 6) {
                Text(say("아이폰 plop 에서 이 QR 을 찍어 주세요")).type(.row, .medium).foregroundStyle(Tone.text)
                if let until = code?.until {
                    TimelineView(.periodic(from: .now, by: 20)) { now in
                        Text(say("\(max(1, Int(until.timeIntervalSince(now.date) / 60 + 0.99)))분 남았어요")).type(.sub).foregroundStyle(Tone.muted).monospacedDigit()
                    }
                }
                Text(hasFailed ? hint : say("QR 은 열쇠와 같아요. 남에게 보이지 마세요.")).type(12).foregroundStyle(Tone.faint)
                Spacer(minLength: Space.small)
                HStack(spacing: Space.small) {
                    GlassButton(say("닫기"), size: .small, action: close).keyboardShortcut(.cancelAction)
                    GlassButton(isCopied ? say("복사했어요") : say("주소 복사"), size: .small) { copy() }.disabled(code == nil)
                }
            }
            .frame(maxWidth: .infinity, minHeight: 156, alignment: .leading)
        }
        .padding(Space.row)
        .onChange(of: joined) { if joined != nil { close() } }
    }

    private var square: some View {
        ZStack {
            // 어두운 화면에서도 QR 은 흰 바탕이라야 카메라가 읽는다
            RoundedRectangle(cornerRadius: Round.large).fill(.white)
            if let picture {
                Image(decorative: picture, scale: 1).interpolation(.none).resizable().padding(close == nil ? Space.large : 6)
                    .accessibilityElement().accessibilityLabel(say("폰으로 찍을 QR"))
            } else if hasFailed {
                Glyph(.info, 26, .light).foregroundStyle(.gray)
            } else {
                ThinkingDots()
            }
        }
        .frame(width: close == nil ? 232 : 156, height: close == nil ? 232 : 156)
        .overlay { if close == nil { RoundedRectangle(cornerRadius: Round.large).strokeBorder(Tone.line, lineWidth: 0.5) } }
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
