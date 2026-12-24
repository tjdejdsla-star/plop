import PlopData
import PlopDesign
import PlopStore
import SwiftUI

/// 폰에서 보는 Mac 의 허용 창. 그 창만 잘라 보이고 사람이 바로 누른다. plop 이 대신 누르지 않는다.
/// Mac 앱에서는 창이 눈앞에 있으므로 아무것도 보이지 않는다. 뜬 창이 없을 때도 자리를 차지하지 않는다.
public struct MacAskCard: View {
    @Environment(Plop.self) private var plop
    /// 닫아 둔 창. Mac 에는 그대로 떠 있고, 다른 창이 뜨면 다시 보인다.
    @State private var hidden: Int?
    /// 아래에 답할 카드가 없으면 창을 크게, 있으면 작게.
    private let isAlone: Bool

    public init(isAlone: Bool = true) { self.isAlone = isAlone }

    public var body: some View {
        #if os(iOS)
        ZStack {
            if let ask = plop.work.macAsks.first, ask.id != hidden {
                AskCard(ask: ask, count: plop.work.macAsks.count, isAlone: isAlone) {
                    hidden = ask.id
                    plop.remark(say("Mac 창은 열려 있어요"))
                }
                .transition(.scale(scale: 0.97, anchor: .top).combined(with: .opacity).combined(with: .offset(y: 8)))
            }
        }
        .animation(Move.small, value: plop.work.macAsks.first?.id == hidden)
        .animation(Move.small, value: plop.work.macAsks)
        #endif
    }
}

#if os(iOS)
private struct AskCard: View {
    let ask: MacAsk
    let count: Int
    let isAlone: Bool
    let close: () -> Void
    @Environment(Plop.self) private var plop
    @Environment(\.go) private var go
    @Environment(\.scenePhase) private var scene
    @State private var sight: Far.Sight?
    @State private var leaving: Task<Void, Never>?
    @State private var wide: CGFloat = 0
    @State private var shows = 0

    private var phase: Far.Sight.Phase { sight?.phase ?? .joining("") }
    private var isLive: Bool { phase == .live }

    var body: some View {
        Card {
            VStack(alignment: .leading, spacing: 0) {
                HStack(spacing: 6) {
                    Glyph(ask.canAnswerAfar ? .mac : .lock, 11.5, .semibold)
                    Text(ask.canAnswerAfar ? say("Mac 권한") : say("Mac 암호 확인")).type(.sub, .semibold)
                }
                .foregroundStyle(Tone.muted)
                Text(head).type(.title).foregroundStyle(Tone.strong).contentTransition(.opacity).padding(.top, 6)
                if let about { Text(about).type(.value).foregroundStyle(Tone.muted).padding(.top, 3) }
                window
                buttons.padding(.top, 12)
            }
            .onGeometryChange(for: CGFloat.self) { $0.size.width } action: { wide = $0 }
        }
        .animation(Move.small, value: phase)
        .accessibilityElement(children: .contain)
        .feel(shows)
        .task(id: plop.id) { await start() }
        .onChange(of: scene) { _, now in
            switch now {
            case .background: sight?.leave(forgets: false)
            case .active: Task { await sight?.comeBack() }
            default: break
            }
        }
        .onAppear {
            shows += 1
            leaving?.cancel()
        }
        // 다른 화면을 잠깐 다녀오는 동안은 이어 둔다. 암호를 넣던 중이면 더 오래
        .onDisappear {
            let rest = if case .login = phase { 300 } else { 30 }
            leaving = Task { [sight] in
                try? await Task.sleep(for: .seconds(rest))
                if !Task.isCancelled { sight?.leave(forgets: false) }
            }
        }
    }

    private func start() async {
        guard sight == nil else {
            await sight?.comeBack()
            return
        }
        let new = Far.Sight(plop)
        sight = new
        #if DEBUG
        if let password = Trial.macPassword { return new.enter(Far.Login(user: "me", password: password)) }
        #endif
        await new.appear()
    }

    private var head: String {
        switch phase {
        case .login: say("Mac 연결")
        case .lost(let lost): lost.title
        case .live: ask.canAnswerAfar ? count > 1 ? say("허용 요청 \(count)건") : say("허용 여부를 선택하세요") : say("Mac 이 암호를 묻고 있어요")
        case .joining, .ended: say("Mac 화면에 허용 창이 떠 있어요")
        }
    }

    private var about: String? {
        switch phase {
        case .login(let why): why ?? (Far.PassBox.has(plop.id) ? say("설정에 저장한 암호를 Face ID 로 넣어요") : say("처음 한 번만 넣어요"))
        case .lost(let lost): lost.sub
        case .live: ask.canAnswerAfar ? count > 1 ? say("하나를 누르면 다음 창이 보여요") : nil : say("그림 아래 키보드 단추로 넣어요")
        case .joining, .ended: say("여는 중이에요")
        }
    }

    // MARK: 창

    @ViewBuilder private var window: some View {
        if let sight {
            switch phase {
            case .live:
                AskGlass(sight: sight, place: ask.place)
                    .frame(width: size.width, height: size.height)
                    .frame(maxWidth: .infinity)
                    .padding(.top, 12)
                if !ask.canAnswerAfar {
                    GlassButton(say("키보드"), .keyboard, wide: true) { sight.glass?.setTyping(!sight.isTyping) }.padding(.top, 8)
                }
            case .login(let why): FarLogin(sight: sight, why: why, isInCard: true).padding(.top, 12)
            default: EmptyView()
            }
        }
    }

    /// 창보다 크지 않게, 그리고 화면을 다 차지하지 않게.
    private var size: CGSize {
        guard let whole = sight?.size, whole.width > 0, ask.place.width > 0, ask.place.height > 0 else { return .zero }
        let (width, height) = (ask.place.width * whole.width, ask.place.height * whole.height)
        let screen = UIApplication.shared.connectedScenes.lazy.compactMap { ($0 as? UIWindowScene)?.screen.bounds.height }.first ?? 852
        let most = isAlone ? max(220, screen * 0.6) : max(150, screen * 0.26)
        let part = min(1, wide / width, most / height)
        return CGSize(width: (width * part).rounded(), height: (height * part).rounded())
    }

    // MARK: 단추

    /// 창이 그려지지 않아도 늘 누를 것이 있게: 화면 전체로 가거나 이 카드를 닫는다.
    private var buttons: some View {
        HStack(spacing: 10) {
            if case .login = phase, Far.PassBox.has(plop.id), let sight {
                GlassButton(say("Face ID 로 열기"), nil, .main, size: .tall, wide: true) { Task { await sight.look() } }
            } else {
                GlassButton(say("Mac 화면 전체 보기"), nil, .main, size: .tall, wide: true) {
                    // 화면 보기는 한 번에 하나만 이어진다
                    sight?.leave(forgets: false)
                    go(.screen)
                }
            }
            GlassButton(say("닫기"), size: .tall, wide: true) {
                sight?.leave(forgets: true)
                close()
            }
            .frame(width: 110)
        }
    }
}
#endif
