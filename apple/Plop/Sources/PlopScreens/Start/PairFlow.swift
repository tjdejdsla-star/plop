#if os(iOS)
import PhotosUI
import PlopDesign
import PlopLink
import PlopStore
import SwiftUI

/// 새 컴퓨터를 잇는 장면들. 첫 실행과 설정이 같은 것을 쓴다.
struct PairFlow: View {
    let pairer: Pairer

    var body: some View {
        ZStack {
            switch pairer.step {
            case .find: PairFind(pairer: pairer)
            case .scan: PairScan(pairer: pairer)
            case .ask(let ticket): PairAsk(ticket: ticket, pairer: pairer)
            case .join(let ticket): joining(ticket)
            case .fail(let why, let ticket): failed(why, ticket)
            }
        }
        .transition(.opacity)
        .animation(Move.small, value: pairer.step)
        .onChange(of: pairer.step) { _, step in
            if case .fail(let why, _) = step { AccessibilityNotification.Announcement(why).post() }
        }
    }

    private func joining(_ ticket: Ticket) -> some View {
        StartScene(say("‘\(ticket.name)’에 잇는 중"), sub: say("컴퓨터가 켜져 있어야 해요")) {
            StartMark(.mac).overlay(alignment: .bottom) { ThinkingDots().offset(y: 26) }
        } acts: {
            GlassButton(say("그만두기"), size: .big, wide: true) { pairer.rest() }
        }
    }

    private func failed(_ why: String, _ ticket: Ticket?) -> some View {
        StartScene(say("잇지 못했어요"), sub: why) {
            StartMark(.info)
        } acts: {
            if ticket != nil {
                GlassButton(say("다시 해 보기"), .retry, .main, size: .big, wide: true) { pairer.join() }
                GlassButton(say("QR 다시 찍기"), size: .big, wide: true) { pairer.scan() }
            } else {
                GlassButton(say("QR 다시 찍기"), .camera, .main, size: .big, wide: true) { pairer.scan() }
                GlassButton(say("다른 방법으로 잇기"), size: .big, wide: true) { pairer.rest() }
            }
        }
    }
}

/// 어떻게 이을지. 카메라 허용은 "QR 찍기"를 누른 다음에야 묻는다.
private struct PairFind: View {
    let pairer: Pairer

    var body: some View {
        StartScene(say("컴퓨터의 QR 을 찍어 주세요"), sub: say("컴퓨터의 plop 에서 설정 › 기기를 열면 QR 이 보여요")) {
            StartMark(.phone)
        } acts: {
            // 내 Apple 계정의 컴퓨터는 찍지 않아도 된다
            ForEach(pairer.mine, id: \.self) { ticket in
                GlassButton(say("‘\(ticket.name)’에 잇기"), .mac, .main, size: .big, wide: true) { pairer.join(mine: ticket) }
            }
            GlassButton(say("QR 찍기"), .camera, pairer.mine.isEmpty ? .main : .plain, size: .big, wide: true) { pairer.scan() }
            Halves {
                PairPhoto(pairer: pairer)
                PairPaste(pairer: pairer)
            }
        }
    }
}

/// 사진 속의 QR. 고른 한 장만 받으므로 사진 보관함 허용을 묻지 않는다.
struct PairPhoto: View {
    let pairer: Pairer
    @State private var isPicking = false
    @State private var photo: PhotosPickerItem?

    var body: some View {
        GlassButton(say("사진에서"), .photo, size: .big, wide: true) { isPicking = true }
            .photosPicker(isPresented: $isPicking, selection: $photo, matching: .images)
            .onChange(of: photo) { _, new in
                guard let new else { return }
                photo = nil
                Task {
                    let text = try? await new.loadTransferable(type: Data.self).flatMap(QR.read)
                    if let text { pairer.read(text) } else { pairer.fail(say("사진에서 QR 을 찾지 못했어요. QR 이 크게 나온 사진을 골라 주세요.")) }
                }
            }
    }
}

/// 복사해 둔 QR 의 주소. 누를 때만 읽는다.
struct PairPaste: View {
    let pairer: Pairer

    var body: some View {
        GlassButton(say("붙여 넣기"), .clip, size: .big, wide: true) {
            if let text = UIPasteboard.general.string, !text.isEmpty { pairer.read(text) } else { pairer.fail(say("복사해 둔 QR 주소가 없어요. 컴퓨터의 QR 아래 ‘주소 복사’를 눌러 주세요.")) }
        }
    }
}

/// 어느 컴퓨터인지 보이고, 처음이면 무엇이 어디로 가는지 알린 뒤에 잇는다.
private struct PairAsk: View {
    let ticket: Ticket
    let pairer: Pairer
    @AppStorage("agreed") private var hasAgreed = false

    var body: some View {
        StartScene(say("‘\(ticket.name)’에 이을까요?"), sub: again) {
            StartMark(.mac)
        } middle: {
            if !hasAgreed { Promise() }
        } acts: {
            GlassButton(hasAgreed ? say("잇기") : say("동의하고 잇기"), nil, .main, size: .big, wide: true) {
                hasAgreed = true
                pairer.join()
            }
            GlassButton(say("다른 컴퓨터 찾기"), size: .big, wide: true) { pairer.rest() }
        }
    }

    private var again: String? {
        pairer.links.knows(ticket) ? say("이미 이어 둔 컴퓨터예요. 다시 이으면 새 연결로 바뀌어요.") : nil
    }
}

/// 바깥 AI 로 무엇이 가는지. 동의하기 전에는 아무것도 보내지 않는다.
struct Promise: View {
    var body: some View {
        Card {
            VStack(alignment: .leading, spacing: Space.medium) {
                line(.shield, say("쓴 말과 붙인 파일은 이 컴퓨터만 풀 수 있게 잠가서 보내요"))
                line(.spark, say("일을 할 때 그 내용이 컴퓨터에 켜 둔 AI 로 가요: Anthropic 의 Claude, OpenAI 의 Codex, Google 의 Gemini"))
                line(.settings, say("어느 AI 를 쓸지는 설정에서 언제든 바꾸거나 끌 수 있어요"))
                if let page = Site.privacy {
                    Link(say("개인정보를 다루는 법"), destination: page).type(.sub, .medium).foregroundStyle(Tone.muted).underline()
                }
            }
            .frame(maxWidth: .infinity, alignment: .leading)
        }
    }

    private func line(_ icon: Icon, _ words: String) -> some View {
        HStack(alignment: .firstTextBaseline, spacing: Space.medium) {
            Glyph(icon, 15).foregroundStyle(Tone.faint).frame(width: 20)
            Text(words).type(.sub).foregroundStyle(Tone.text).fixedSize(horizontal: false, vertical: true)
        }
    }
}

/// plop 을 받는 곳. 주소는 앱의 Info.plist 의 `PlopSite` 에 있다(짓는 사람마다 다르다).
nonisolated enum Site {
    static var home: URL? {
        guard let name = Bundle.main.object(forInfoDictionaryKey: "PlopSite") as? String, !name.isEmpty else { return nil }
        return URL(string: "https://\(name)")
    }

    static var privacy: URL? { home?.appending(path: "privacy") }
}
#endif
