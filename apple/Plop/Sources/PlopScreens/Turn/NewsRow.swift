import PlopData
import PlopDesign
import PlopStore
import SwiftUI

extension Plop {
    /// 새 결과 하나를 본 것으로.
    func seen(_ result: Inbox.Result) {
        if let thread = result.chat?.id { seen(thread: thread) } else if let job = result.job { seen(job: job) }
    }
}

/// 다른 데서 온 소식 하나. 누르면 그 자리에서 펼쳐 읽고 답한다.
struct NewsRow: View {
    let news: News
    @Environment(Plop.self) private var plop
    @State private var open = false
    @Environment(\.unfold) private var unfold

    var body: some View {
        VStack(alignment: .leading, spacing: Space.medium) {
            Button(action: toggle) { face }.buttonStyle(DimStyle()).feel(open)
            if open { inside.padding(.leading, PlopDesign.Mark.slot + Space.small) }
        }
        .padding(.horizontal, Space.medium)
        .padding(.vertical, Space.small + 2)
        .heldMenu { [[MenuItem(say("읽은 것으로"), .check) { plop.read(news) }]] }
    }

    private var face: some View {
        HStack(alignment: .top, spacing: Space.small) {
            (news.isUnread ? PlopDesign.Mark.fresh : .none).frame(height: 20)
            VStack(alignment: .leading, spacing: 2) {
                HStack(spacing: Space.small) {
                    Text(news.who ?? "plop").type(.sub, .medium).foregroundStyle(Tone.muted)
                    Spacer(minLength: Space.small)
                    if let at = news.at { Text(Moment.ago(at)).type(.tag, .regular).foregroundStyle(Tone.faint) }
                }
                if !news.text.isEmpty {
                    Text(news.text).type(.row).foregroundStyle(Tone.text).lineLimit(open ? nil : 2).multilineTextAlignment(.leading)
                } else if let title = news.card?.title {
                    Text(title).type(.row).foregroundStyle(Tone.text).lineLimit(2).multilineTextAlignment(.leading)
                }
            }
        }
        .contentShape(Rectangle())
    }

    private var inside: some View {
        VStack(alignment: .leading, spacing: Space.medium) {
            if let card = news.card { NewsFace(card: card) }
            ForEach(news.older) { old in
                HStack(alignment: .firstTextBaseline, spacing: Space.small) {
                    if let at = old.at { Text(Moment.ago(at)).type(.tag, .regular).foregroundStyle(Tone.faint) }
                    Text(old.text).type(.sub).foregroundStyle(Tone.muted)
                }
            }
            if !news.options.isEmpty {
                FlowRow(line: Space.small) {
                    ForEach(news.options.indices, id: \.self) { i in
                        GlassButton(news.options[i], size: .small) { if Press.take() { plop.reply(to: news, option: i) } }
                    }
                }
            }
            WriteRow(hint: say("답하기")) { text in
                if Press.take() { plop.reply(to: news, text) }
                withAnimation(Move.small) { open = false }
            }
        }
    }

    private func toggle() {
        unfold { open.toggle() }
        plop.read(news)
    }
}
