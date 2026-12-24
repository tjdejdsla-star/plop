import PlopData
import PlopDesign
import PlopStore
import SwiftUI

/// plop 이 먼저 해 보자고 하는 메모. 목록의 맨 위에서 그 자리에서 답한다.
struct MemoOffer: View {
    let memo: Memo
    @Environment(\.go) private var go

    var body: some View {
        VStack(alignment: .leading, spacing: 14) {
            Button { go(.memo(memo.id)) } label: {
                VStack(alignment: .leading, spacing: 6) {
                    HStack(spacing: 7) {
                        MemoDot(memo: memo)
                        Text(say("plop 의 제안")).type(.tag, .semibold).foregroundStyle(Tone.faint)
                    }
                    Text(memo.title).type(.row, .semibold).foregroundStyle(Tone.strong).lineLimit(3).padding(.top, 2)
                    if let ask = memo.question ?? memo.step ?? memo.line { Text(ask).type(.value).foregroundStyle(Tone.muted) }
                    if let why = memo.why { Text(why).type(.sub).foregroundStyle(Tone.faint) }
                }
                .multilineTextAlignment(.leading)
                .frame(maxWidth: .infinity, alignment: .leading)
                .contentShape(Rectangle())
            }
            .buttonStyle(DimStyle())
            MemoActs(memo: memo)
        }
        .padding(EdgeInsets(top: 16, leading: 18, bottom: 14, trailing: 18))
        .floats()
    }
}

/// 지금 이 메모에 할 만한 것. 으뜸은 하나뿐이고 오른쪽 끝에 둔다.
struct MemoActs: View {
    let memo: Memo
    @Environment(Plop.self) private var plop
    @Environment(\.go) private var go

    var body: some View {
        switch memo.state {
        case .reading: EmptyView()
        case .folded:
            Pills {
                GlassButton(say("삭제"), size: .answer) { plop.delete(memos: [memo.id]) }
                GlassButton(say("다시 담기"), nil, .main, size: .answer) { plop.press(memo: memo.id, .unfold) }
            }
        case .applied:
            Pills {
                GlassButton(say("적용 되돌리기"), size: .answer) { plop.press(memo: memo.id, .unapply) }
                if let thread = memo.thread { GlassButton(say("스레드 보기"), nil, .main, size: .answer) { go(.thread(thread)) } }
            }
        case .out:
            ViewThatFits(in: .horizontal) {
                Pills {
                    later
                    apply
                }
                Pills { later } below: { apply }
            }
        case .kept:
            if memo.reminder != nil {
                Pills { GlassButton(say("알림 취소"), size: .answer) { plop.press(memo: memo.id, .unremind) } }
            } else if memo.step != nil {
                Pills { apply }
            }
        }
    }

    private var later: some View { GlassButton(say("나중에"), size: .answer) { plop.press(memo: memo.id, .later) } }

    @ViewBuilder private var apply: some View {
        GlassButton(say("내일 알려 주기"), nil, memo.canApply ? .plain : .main, size: .answer) { plop.tell(memo: API.remind(memo: memo.id, "")) }
        if memo.canApply { GlassButton(memo.act ?? say("적용하기"), nil, .main, size: .answer) { plop.tell(memo: API.apply(memo: memo.id)) } }
    }
}

/// 오른쪽 끝에 모아 둔 단추들. 두 줄로 나눌 때는 아래 줄을 따로 준다.
struct Pills<Top: View, Below: View>: View {
    private let top: Top
    private let below: Below?

    init(@ViewBuilder top: () -> Top, @ViewBuilder below: () -> Below) {
        self.top = top()
        self.below = below()
    }

    var body: some View {
        VStack(alignment: .trailing, spacing: Space.small) {
            GlassRow { top }
            if let below { GlassRow { below } }
        }
        .frame(maxWidth: .infinity, alignment: .trailing)
    }
}

extension Pills where Below == EmptyView {
    init(@ViewBuilder _ top: () -> Top) {
        self.top = top()
        below = nil
    }
}
