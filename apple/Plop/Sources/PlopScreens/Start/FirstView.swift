#if os(iOS)
import PlopDesign
import PlopStore
import PlopWater
import SwiftUI

/// 막 이은 뒤의 한 장: 알림을 받을지. 묻지 않고 저절로 이어졌으면, 무엇이 어디로 가는지부터 알린다.
public struct FirstView: View {
    private let done: () -> Void
    @AppStorage("agreed") private var hasAgreed = false
    @AppStorage(NoticeAgain.key) private var isLater = false
    @State private var isOn = false
    @Environment(Plop.self) private var plop

    public init(done: @escaping () -> Void) { self.done = done }

    public var body: some View {
        ZStack {
            if hasAgreed || isShot {
                NoticeAsk(later: { isLater = true }, done: done)
            } else {
                ConsentPage(name: plop.name, sub: say("같은 Apple 계정이라 QR 코드 없이 연결했어요."), yes: say("시작하기"), isOn: $isOn) { hasAgreed = true }
            }
        }
        .transition(.opacity)
        .animation(Move.small, value: hasAgreed)
        .background(Tone.page.ignoresSafeArea())
    }

    private var isShot: Bool {
        #if DEBUG
        Trial.start == "notice"
        #else
        false
        #endif
    }
}

public extension View {
    /// "나중에"로 미룬 사람에게 첫 일이 끝났을 때 한 번만 더 권한다. 둘러보는 중이면 묻지 않는다.
    func asksNoticeAgain(_ plop: Plop, isTour: Bool) -> some View { modifier(NoticeAgain(plop: plop, isTour: isTour)) }
}

private struct NoticeAgain: ViewModifier {
    static let key = "noticeLater"

    /// 처음 이어져 지난 결과가 온 것과 첫 일이 끝난 것을 가른다.
    private struct Mark: Equatable {
        let hasSeen: Bool
        let last: Int?
    }

    let plop: Plop
    let isTour: Bool
    @AppStorage(key) private var isLater = false
    @State private var isAsking = false

    func body(content: Content) -> some View {
        content
            .overlay {
                if isAsking {
                    NoticeAsk(done: { isAsking = false }).background(Tone.page.ignoresSafeArea()).furnished(by: plop).transition(.opacity)
                }
            }
            .animation(Move.small, value: isAsking)
            .onChange(of: Mark(hasSeen: plop.hasSeen, last: plop.work.outcomes.first?.id)) { old, new in
                guard isLater, !isTour, old.hasSeen, old.last == nil, new.last != nil else { return }
                isLater = false
                Task {
                    guard await Permit.now() == .unasked else { return }
                    // 물방울이 결과를 들고 오는 것을 먼저 보인다
                    try? await Task.sleep(for: .seconds(2.5))
                    isAsking = true
                }
            }
    }
}

/// 시스템의 물음은 한 번뿐이라, 무엇을 알리는지 먼저 보이고 누를 때만 시스템에 묻는다.
private struct NoticeAsk: View {
    var later: () -> Void = {}
    let done: () -> Void
    @State private var isBusy = false
    @State private var water = WaterDirector()

    var body: some View {
        WaterStage(water) {
            JoinPage {
                Spacer(minLength: 40)
                WaterHome(radius: 46).frame(width: 96, height: 96)
                Text(say("알림을 받을까요?")).type(.big, .bold).accessibilityAddTraits(.isHeader).padding(.top, 28)
                Text(say("작업이 끝나거나 승인이 필요하면 알려 드려요.")).type(.row).foregroundStyle(Tone.faint)
                    .fixedSize(horizontal: false, vertical: true).padding(.top, 10).padding(.horizontal, 12)
                VStack(spacing: 10) {
                    sample(say("작업 완료"), say("이번 주 일정 정리 · 11초"), say("지금"))
                    sample(say("내 차례"), say("블로그 글을 게시할까요?"), say("2분 전"))
                }
                .padding(.top, 32)
                Spacer(minLength: 24)
                StartButton(say("알림 켜기")) {
                    isBusy = true
                    Task {
                        _ = await Permit.ask()
                        done()
                    }
                }
                .disabled(isBusy)
                StartWord(title: say("나중에")) {
                    later()
                    done()
                }
                .padding(.top, 4).padding(.bottom, 12)
            }
        }
        .onAppear {
            (water.sound, water.touches) = (Taste.sound(), Taste.touches)
            water.appear()
        }
        .onDisappear { water.leave() }
        // 전에 이미 골랐으면 다시 묻지 않는다
        .task { if let now = await Permit.now(), now != .unasked { done() } }
    }

    /// 알림이 오면 보일 모습.
    private func sample(_ title: String, _ words: String, _ when: String) -> some View {
        HStack(alignment: .top, spacing: 12) {
            BrandMark(height: 7.7).foregroundStyle(Tone.inverse).frame(width: 34, height: 34)
                .background(Tone.strong, in: RoundedRectangle(cornerRadius: 8, style: .continuous))
            VStack(alignment: .leading, spacing: 2) {
                HStack {
                    Text(title).type(.value, .semibold).foregroundStyle(Tone.strong)
                    Spacer(minLength: 6)
                    Text(when).type(.tag, .regular).foregroundStyle(Tone.faint)
                }
                Text(words).type(.value).foregroundStyle(Tone.muted).lineLimit(1)
            }
        }
        .multilineTextAlignment(.leading)
        .padding(.horizontal, 14).padding(.vertical, 12)
        .background(Tone.card, in: RoundedRectangle(cornerRadius: 22, style: .continuous))
        .overlay { RoundedRectangle(cornerRadius: 22, style: .continuous).strokeBorder(Tone.line, lineWidth: 1) }
        .accessibilityElement(children: .combine)
        .accessibilityLabel(say("알림 미리 보기, \(title), \(words)"))
    }
}
#endif
