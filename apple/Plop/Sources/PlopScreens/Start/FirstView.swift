#if os(iOS)
import PlopDesign
import PlopStore
import SwiftUI

/// 막 이은 뒤의 장면: 첫 한 줄을 맡겨 보고, 끝나면 알려 줘도 될지 묻는다. 까닭이 눈앞에 있을 때 물어야 고를 수 있다.
/// 묻지 않고 저절로 이어졌으면, 무엇이 어디로 가는지부터 알린다.
public struct FirstView: View {
    private let done: () -> Void
    @State private var isSent = false
    @AppStorage("agreed") private var hasAgreed = false
    @Environment(Plop.self) private var plop

    public init(done: @escaping () -> Void) {
        self.done = done
        #if DEBUG
        _isSent = State(initialValue: Trial.start == "notice")
        #endif
    }

    public var body: some View {
        ZStack {
            if !hasAgreed { promise } else if isSent { NoticeAsk(done: done) } else { line }
        }
        .animation(Move.small, value: isSent)
        .animation(Move.small, value: hasAgreed)
        .background(Tone.page)
    }

    private var promise: some View {
        StartScene(say("‘\(plop.name)’에 저절로 이었어요"), sub: say("같은 Apple 계정이라 QR 을 찍지 않아도 돼요")) {
            StartMark(.check)
        } middle: {
            Promise()
        } acts: {
            GlassButton(say("동의하고 시작하기"), nil, .main, size: .big, wide: true) { hasAgreed = true }
        }
    }

    private var line: some View {
        StartScene(say("‘\(plop.name)’에 이었어요"), sub: say("첫 일을 맡겨 볼까요? 골라도 되고 직접 써도 돼요")) {
            StartMark(.check)
        } middle: {
            Rows {
                ForEach(Self.ideas, id: \.self) { idea in
                    Row(idea) {
                        plop.pens[.home].text = idea
                        plop.pens[.home].isTyping = true
                    } lead: { EmptyView() } tail: { EmptyView() }
                }
            }
        } acts: {
            WriteBar(.home, say("맡길 일을 한 줄로")) { _ in next() }
                // 쓰는 칸이 스스로 띄우는 만큼 당겨 위의 줄과 맞춘다
                .padding(.horizontal, -Space.medium)
            GlassButton(say("나중에 할게요"), size: .small, action: next)
        }
    }

    private func next() {
        // 첫 화면이 같은 쓰는 칸을 쓴다. 두면 그 화면이 글자판을 올린 채로 열린다
        plop.pens[.home].isTyping = false
        isSent = true
    }

    private static var ideas: [String] {
        [say("이번 주말에 가 볼 만한 곳 세 군데 찾아 줘"), say("다운로드 폴더에 무엇이 쌓였는지 정리해서 보여 줘"), say("오늘 알아 두면 좋을 소식 세 줄로 알려 줘")]
    }
}

/// 알림을 받을지. 시스템의 물음은 한 번뿐이라, 무엇을 알리는지 먼저 보인다.
private struct NoticeAsk: View {
    let done: () -> Void
    @State private var isBusy = false

    var body: some View {
        StartScene(say("끝나면 알려 드릴까요?"), sub: say("일은 컴퓨터가 하니 폰은 넣어 두셔도 돼요. 고를 것이 생기거나 일이 끝날 때만 알려요")) {
            StartMark(.bell, turn: true)
        } middle: {
            VStack(spacing: Space.small) {
                sample(say("고를 것이 하나 있어요"), say("토요일 오전과 오후 가운데 언제가 좋을까요?"))
                sample(say("다 됐어요"), say("가 볼 만한 곳 세 군데를 찾았어요"))
            }
            .accessibilityHidden(true)
        } acts: {
            GlassButton(say("알림 받기"), .bell, .main, size: .big, wide: true) {
                isBusy = true
                Task {
                    _ = await Permit.ask()
                    done()
                }
            }
            .disabled(isBusy)
            GlassButton(say("나중에"), size: .big, wide: true, action: done)
        }
        // 전에 이미 골랐으면 다시 묻지 않는다
        .task { if let now = await Permit.now(), now != .unasked { done() } }
    }

    private func sample(_ title: String, _ words: String) -> some View {
        Card(pad: Space.medium) {
            HStack(spacing: Space.medium) {
                Glyph(.plop, 22).foregroundStyle(Tone.strong)
                VStack(alignment: .leading, spacing: 2) {
                    Text(title).type(.sub, .semibold).foregroundStyle(Tone.strong)
                    Text(words).type(.sub).foregroundStyle(Tone.muted)
                }
                Spacer(minLength: 0)
            }
        }
    }
}
#endif
