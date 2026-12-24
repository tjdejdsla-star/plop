#if os(iOS)
import PhotosUI
import PlopDesign
import PlopLink
import PlopStore
import PlopWater
import SwiftUI

/// 새 컴퓨터를 잇는 차례: 찾기, 어느 컴퓨터인지 확인하기. 첫 실행과 설정이 같은 것을 쓴다.
struct PairFlow: View {
    let pairer: Pairer
    /// 첫 실행에만 있다.
    var tour: (() -> Void)?

    var body: some View {
        ZStack {
            switch pairer.step {
            case .find, .scan, .fail(_, nil): PairWelcome(pairer: pairer, tour: tour)
            case .ask(let ticket), .join(let ticket), .fail(_, let ticket?): PairAsk(ticket: ticket, pairer: pairer)
            }
        }
        .transition(.opacity)
        .animation(Move.small, value: pairer.step)
        .onChange(of: pairer.step) { _, step in
            if case .fail(let why, _) = step { AccessibilityNotification.Announcement(why).post() }
        }
    }
}

extension Pairer {
    /// 잇지 못한 까닭.
    var problem: String? { if case .fail(let why, _) = step { why } else { nil } }
}

/// 첫 장: 컴퓨터에서 무엇을 열지와 QR 읽기.
private struct PairWelcome: View {
    let pairer: Pairer
    let tour: (() -> Void)?
    @State private var water = WaterDirector()
    @State private var isPicking = false
    @State private var isTyping = false
    @State private var photo: PhotosPickerItem?
    @State private var height = CGFloat.infinity
    @Environment(\.openURL) private var open
    @Environment(\.dynamicTypeSize) private var textSize

    var body: some View {
        WaterStage(water) {
            JoinPage(isNamed: true) {
                Spacer(minLength: isTight ? 18 : 32)
                WaterHome(radius: isTight ? 36.5 : 56).padding(.vertical, isTight ? 2.2 : 3.4)
                Text(say("내 Mac에 연결")).type(.big, .bold).accessibilityAddTraits(.isHeader).padding(.top, isTight ? 18 : 34)
                guide.padding(.top, 14)
                Spacer(minLength: isTight ? 24 : 44)
                if let problem = pairer.problem { Text(problem).type(.value).foregroundStyle(Tone.danger).padding(.bottom, 16) }
                // 내 Apple 계정의 컴퓨터는 찍지 않아도 된다
                ForEach(pairer.mine, id: \.self) { ticket in
                    StartButton(say("‘\(ticket.name)’에 연결"), .mac) { pairer.join(mine: ticket) }.padding(.bottom, 10)
                }
                // 카메라 허용은 이것을 누른 다음에야 묻는다
                StartButton(say("QR 코드 스캔"), .scan) { pairer.scan() }
                others.padding(.top, 4)
                if let tour {
                    Spacer(minLength: isTight ? 12 : 22)
                    StartWord(title: say("Mac 없이 둘러보기"), weight: .semibold, height: 44, tone: Tone.strong, action: tour)
                    Text(say("입력한 내용은 Mac이나 AI에 보내지 않아요.")).type(.sub).foregroundStyle(Tone.faint)
                }
                Spacer(minLength: 20)
                foot.padding(.bottom, 8)
            }
        }
        .onGeometryChange(for: CGFloat.self) { $0.size.height } action: { height = $0 }
        .onAppear {
            (water.sound, water.touches) = (Taste.sound(), Taste.touches)
            water.appear()
        }
        .onDisappear { water.leave() }
        .photosPicker(isPresented: $isPicking, selection: $photo, matching: .images)
        .onChange(of: photo) { _, new in read(new) }
        .sheet(isPresented: Binding { pairer.step == .scan } set: { if !$0, pairer.step == .scan { pairer.rest() } }) {
            PairScan(pairer: pairer) {
                pairer.rest()
                isPicking = true
            }
        }
        .sheet(isPresented: $isTyping) { PairAddress { pairer.read($0) }.presentationDetents([.medium, .large]) }
    }

    /// 키가 작은 폰이거나 글이 아주 크면 물방울과 빈 곳이 물러난다.
    private var isTight: Bool { height < 660 || textSize.isAccessibilitySize }

    /// 한 줄에 들지 않으면 뜻이 끊기는 자리에서 나눈다.
    private var guide: some View {
        VStack(spacing: 7) {
            ViewThatFits(in: .horizontal) {
                Text(say("Mac에서 plop을 열어 주세요.")).fixedSize()
                Text(say("Mac에서 plop을\n열어 주세요."))
            }
            .type(.row).foregroundStyle(Tone.faint)
            ViewThatFits(in: .horizontal) {
                Text(say("설정  ›  Mac  ›  기기  ›  새 기기 연결")).fixedSize()
                VStack(spacing: 4) {
                    Text(say("설정  ›  Mac  ›  기기"))
                    Text(say("새 기기 연결"))
                }
            }
            .type(.value, .medium).foregroundStyle(Tone.muted)
        }
        .fixedSize(horizontal: false, vertical: true)
        .accessibilityElement(children: .ignore)
        .accessibilityLabel(say("Mac에서 plop을 열고 설정, Mac, 기기 순서로 이동해 새 기기 연결을 선택하세요."))
    }

    private var others: some View {
        Menu {
            Button(say("사진에서 QR 코드 선택"), systemImage: "photo") { isPicking = true }
            Button(say("연결 주소 입력"), systemImage: "link") { isTyping = true }
        } label: {
            HStack(spacing: 6) {
                Text(say("다른 방법으로 연결")).type(.value, .medium)
                Glyph(.down, 12, .bold)
            }
            .foregroundStyle(Tone.muted).frame(minHeight: 48).contentShape(Rectangle())
        }
    }

    @ViewBuilder private var foot: some View {
        if let home = Site.home, let privacy = Site.privacy {
            ViewThatFits(in: .horizontal) {
                HStack(spacing: 20) { ways(home, privacy) }
                VStack(spacing: 0) { ways(home, privacy) }
            }
            .buttonStyle(DimStyle())
            .type(.sub)
            .foregroundStyle(Tone.faint)
        }
    }

    @ViewBuilder private func ways(_ home: URL, _ privacy: URL) -> some View {
        if Novel.send.isIn {
            Menu {
                Button(say("홈페이지 열기"), systemImage: "safari") { open(home) }
                Button(say("Mac으로 주소 보내기"), systemImage: "square.and.arrow.up") { Sender.offer(home) }
            } label: { foot(say("Mac 앱 받기")) }
        } else {
            Button { open(home) } label: { foot(say("Mac 앱 받기")) }
        }
        Button { open(privacy) } label: { foot(say("개인정보 처리방침")) }
    }

    private func foot(_ title: String) -> some View {
        Text(title).fixedSize(horizontal: true, vertical: false).frame(minHeight: 44).contentShape(Rectangle())
    }

    /// 고른 한 장만 받으므로 사진 보관함 허용을 묻지 않는다.
    private func read(_ new: PhotosPickerItem?) {
        guard let new else { return }
        photo = nil
        Task {
            let text = try? await new.loadTransferable(type: Data.self).flatMap(QR.read)
            if let text { pairer.read(text) } else { pairer.fail(say("사진에서 plop QR 코드를 찾지 못했어요.")) }
        }
    }
}

/// 복사해 온 주소를 적는 장.
private struct PairAddress: View {
    let receive: (String) -> Void
    @State private var text = ""
    @Environment(\.dismiss) private var dismiss

    var body: some View {
        StartSheet(say("연결 주소 입력")) {
            VStack(alignment: .leading, spacing: 16) {
                Text(say("Mac의 plop에서 복사한 주소를 붙여넣으세요.")).type(.row).foregroundStyle(Tone.faint)
                SecureField(say("연결 주소"), text: $text)
                    .textInputAutocapitalization(.never).autocorrectionDisabled().submitLabel(.done).privacySensitive()
                    .type(.row)
                    .padding(16).background(Tone.fill, in: RoundedRectangle(cornerRadius: 16, style: .continuous))
                    .onSubmit(send)
                StartButton(say("주소 확인"), action: send).disabled(said.isEmpty)
                Spacer(minLength: 0)
            }
        }
    }

    private var said: String { text.trimmingCharacters(in: .whitespacesAndNewlines) }

    private func send() {
        guard !said.isEmpty else { return }
        dismiss()
        receive(said)
    }
}

/// 이 화면들에서 올라오는 장: 가운데 이름과 왼쪽 "취소".
struct StartSheet<Content: View>: View {
    private let title: String
    private let content: Content
    @Environment(\.dismiss) private var dismiss

    init(_ title: String, @ViewBuilder content: () -> Content) {
        self.title = title
        self.content = content()
    }

    var body: some View {
        NavigationStack {
            content.padding(24).frame(maxWidth: .infinity, maxHeight: .infinity)
                .navigationTitle(title).navigationBarTitleDisplayMode(.inline)
                .toolbar { ToolbarItem(placement: .cancellationAction) { Button(say("취소")) { dismiss() } } }
        }
        .tint(Tone.strong)
        .foregroundStyle(Tone.strong)
    }
}

/// 어느 컴퓨터인지 보이고, 무엇이 어디로 가는지 알린 뒤에 잇는다.
private struct PairAsk: View {
    let ticket: Ticket
    let pairer: Pairer
    @AppStorage("agreed") private var hasAgreed = false
    @State private var isOn = false

    var body: some View {
        ConsentPage(
            name: ticket.name, family: ticket.family, sub: pairer.links.knows(ticket) ? say("이미 연결한 Mac이에요. 새 연결로 바뀌어요.") : say("연결하려는 Mac이 맞나요?"),
            yes: isJoining ? say("연결하는 중…") : say("이 Mac 연결하기"), problem: pairer.problem, isBusy: isJoining, isOn: $isOn
        ) {
            hasAgreed = true
            pairer.join()
        } no: {
            pairer.rest()
        }
        .onAppear { isOn = hasAgreed }
    }

    private var isJoining: Bool { if case .join = pairer.step { true } else { false } }
}

/// 바깥 AI 로 무엇이 가는지. 허용하기 전에는 아무것도 보내지 않는다.
struct ConsentPage: View {
    let name: String
    var family: String?
    let sub: String
    let yes: String
    var problem: String?
    var isBusy = false
    @Binding var isOn: Bool
    let send: () -> Void
    var no: (() -> Void)?
    @Environment(\.openURL) private var open

    var body: some View {
        JoinPage(isNamed: true) {
            Spacer(minLength: 36)
            MacMark(name: name, family: family)
            Text(name).type(.big, .bold).padding(.top, 18).accessibilityAddTraits(.isHeader)
            Text(sub).type(.row).foregroundStyle(Tone.faint).padding(.top, 8)
            Spacer(minLength: 28)
            words
            Spacer(minLength: 28)
            if let problem { Text(problem).type(.value).foregroundStyle(Tone.danger).padding(.bottom, 16) }
            StartButton(yes, action: send).disabled(!isOn || isBusy)
            // 저절로 잇는 것은 컴퓨터가 켜질 때까지 다시 해 본다. 그사이에도 그만둘 수 있다
            if let no { StartWord(title: say("취소"), height: 52, tone: Tone.strong, action: no) }
            if let privacy = Site.privacy {
                Button { open(privacy) } label: { Text(say("개인정보 처리방침")).type(.sub).foregroundStyle(Tone.faint).frame(minHeight: 44) }
                    .buttonStyle(DimStyle()).padding(.bottom, 8)
            }
        }
    }

    private var words: some View {
        VStack(alignment: .leading, spacing: 14) {
            Text(say("이 기기에서 Mac에 작업을 맡기고 결과를 볼 수 있어요."))
            Text(say("요청, 사진, 음성, 파일과 관련 작업 내용은 Mac에서 선택한 AI 서비스(OpenAI, Anthropic, Google 등)에 전송될 수 있어요."))
            Text(say("설정에서 AI 서비스를 바꾸거나 Mac 연결을 끊어 전송을 멈출 수 있어요.")).foregroundStyle(Tone.faint)
            Hairline().padding(.vertical, 4)
            Toggle(isOn: $isOn) { Text(say("AI에 작업 내용 전송 허용")).type(.row, .semibold) }
                .frame(minHeight: 44).tint(.green).disabled(isBusy)
        }
        .type(.row)
        .multilineTextAlignment(.leading)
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
