#if os(iOS)
import PlopDesign
import PlopLink
import PlopStore
import SwiftUI

/// 이어 둔 컴퓨터에 아직 한 번도 닿지 못했거나 컴퓨터가 이 폰을 지웠을 때, 빈 화면 대신 까닭을 보인다.
/// 전에 본 것이 남아 있으면 덮지 않는다.
public struct MacMissing: View {
    @Environment(Plop.self) private var plop
    @Environment(Links.self) private var links: Links?
    @Environment(\.go) private var go
    @State private var isLate = false
    /// 글부터 쓰거나 설정을 열려고 치웠다. 다시 닿을 때까지 덮지 않는다.
    @State private var isAside = false
    @State private var isFinding = false
    @State private var hasTried = false

    public init() {}

    public var body: some View {
        ZStack {
            if isLate, isBare, !isAside { page.transition(.opacity) }
        }
        .animation(Move.small, value: isLate && isBare && !isAside)
        .task(id: isBare) {
            guard isBare else { return (isLate, isAside, hasTried) = (false, false, false) }
            // 켜자마자 잠깐 비는 것은 말하지 않는다
            if !isShot, plop.reach != .unpaired { try? await Task.sleep(for: .seconds(2)) }
            if !Task.isCancelled { isLate = true }
        }
    }

    private var isBare: Bool { isShot || plop.reach == .unpaired || (plop.reach != .live && !plop.hasSeen) }

    private var isShot: Bool {
        #if DEBUG
        Trial.start == "missing"
        #else
        false
        #endif
    }

    private var isGone: Bool { plop.reach == .unpaired }
    /// 첫 화면에 아직 못 보낸 말이 있다.
    private var hasUnsent: Bool { plop.home.rows.contains { if case .sending = $0 { true } else { false } } }
    private var isOffline: Bool { links?.state == .apart(.phoneOffline) }

    private var page: some View {
        JoinPage {
            Spacer(minLength: 32)
            MacMark(name: plop.name)
            Text(isGone ? say("연결이 지워졌어요") : say("Mac에 연결하는 중")).type(.big, .bold).accessibilityAddTraits(.isHeader).padding(.top, 24)
            Text(plop.name).type(.row, .semibold).padding(.top, 10)
            VStack(spacing: 4) { why }.type(.row).foregroundStyle(Tone.faint).padding(.top, 18)
            Spacer(minLength: 40)
            if hasTried, !isFinding, !isGone { Text(say("연결 안 됨")).type(.value).foregroundStyle(Tone.faint).padding(.bottom, 14) }
            if isGone {
                StartButton(say("다시 연결")) { aside(.pair) }
            } else {
                StartButton(isFinding ? say("확인하는 중…") : say("다시 시도"), action: find).disabled(isFinding)
                StartWord(title: hasUnsent ? say("대기함과 글쓰기") : say("먼저 글쓰기"), height: 52, tone: Tone.strong) {
                    aside(.home)
                    plop.pens[.home].isTyping = true
                }
            }
            Button { aside(.settings(.phones, at: "/mine")) } label: { Text(say("연결 설정")).type(.value).frame(minHeight: 48).contentShape(Rectangle()) }
                .buttonStyle(DimStyle())
            Spacer(minLength: 20)
        }
    }

    @ViewBuilder private var why: some View {
        if isGone {
            Text(say("이 아이폰의 연결이 Mac에서 지워졌어요."))
            Text(say("Mac에서 새 QR을 열고 다시 연결해 주세요."))
        } else if isOffline {
            Text(say("인터넷 연결을 확인해 주세요."))
        } else {
            Text(say("Mac이 켜져 있는지,"))
            Text(say("plop이 열려 있는지 확인해 주세요."))
        }
    }

    private func aside(_ place: Place) {
        isAside = true
        go(place)
    }

    private func find() {
        isFinding = true
        links?.retry()
        Task {
            try? await Task.sleep(for: .seconds(1.2))
            (isFinding, hasTried) = (false, true)
        }
    }
}
#endif
