import PlopData
import PlopDesign
import PlopStore
import SwiftUI

/// 안 본 결과와 다른 데서 온 소식.
struct FreshList: View {
    @Environment(Plop.self) private var plop

    var body: some View {
        Loaded(plop.work.inbox) { inbox in
            if inbox.results.isEmpty, inbox.news.isEmpty {
                Blank(say("새 결과가 없어요"), .tray, sub: say("일이 끝나면 여기에 모여요")).frame(maxHeight: .infinity, alignment: .top)
            } else {
                Column(width: Extent.reading) {
                    ForEach(inbox.results) { FreshRow(result: $0) }
                    if !inbox.news.isEmpty { news(inbox.news) }
                }
                .animation(Move.small, value: inbox.results.map(\.id))
                .refreshable { await plop.work.inbox.reload() }
            }
        }
    }

    @ViewBuilder private func news(_ all: [News]) -> some View {
        SectionHead(say("소식"), count: all.count) {
            if all.contains(where: \.isUnread) { WordButton(say("모두 읽음"), step: .sub) { plop.readAllNews() } }
        }
        .padding(.horizontal, Space.medium)
        .padding(.top, Space.group)
        ForEach(all) { NewsRow(news: $0) }
    }
}

/// 새 결과 하나. 같은 스레드의 앞의 것은 접혀 있다.
private struct FreshRow: View {
    let result: Inbox.Result
    @Environment(Plop.self) private var plop
    @Environment(\.go) private var go
    @State private var open = false
    @State private var later = false

    var body: some View {
        VStack(alignment: .leading, spacing: 0) {
            Row(result.title, sub: line, action: show) { PlopDesign.Mark.fresh } tail: {
                HStack(spacing: Space.small) {
                    if let at = result.at { Text(Moment.ago(at)).type(.tag, .regular).foregroundStyle(Tone.faint) }
                    if let ai = result.chat?.worker ?? result.chat?.ais.first { EngineDot(ai.dot, side: 7) }
                }
            }
            .liftedRow()
            .heldMenu { [menu] }
            .popup($later) { LaterMenu { date in if let id = result.chat?.id { plop.later(thread: id, until: date) } } }
            if !result.older.isEmpty { older }
        }
    }

    private var line: String? {
        let words = [result.chat?.project, result.chat?.end?.head ?? result.chat?.line].compactMap(\.self)
        return words.isEmpty ? nil : words.joined(separator: " · ")
    }

    private var older: some View {
        VStack(alignment: .leading, spacing: 0) {
            WordButton(open ? say("앞의 결과 접기") : say("앞의 결과 \(result.older.count)개"), .down, step: .sub) {
                withAnimation(Move.small) { open.toggle() }
            }
            if open {
                ForEach(result.older) { old in
                    Row(old.title, note: old.at.map { Moment.ago($0) }) { go(.result(old.id)) }.denseRows()
                }
                .padding(.leading, -Space.medium)
            }
        }
        // 위 줄의 글이 시작하는 자리에 맞춘다
        .padding(.leading, Space.medium + PlopDesign.Mark.slot + Space.small)
    }

    private var menu: [MenuItem] {
        var items = [MenuItem(say("본 것으로"), .check, action: seen)]
        if let job = result.job { items.append(MenuItem(say("결과 크게 보기"), .widen) { go(.result(job)) }) }
        if result.chat != nil { items.append(MenuItem(say("나중에 보기"), .history) { later = true }) }
        return items
    }

    private func show() {
        if let thread = result.chat?.id { go(.thread(thread)) } else if let job = result.job { go(.result(job)) }
        seen()
    }

    private func seen() { plop.seen(result) }
}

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

    var body: some View {
        VStack(alignment: .leading, spacing: Space.medium) {
            Button(action: toggle) { face }.buttonStyle(DimStyle())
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
        withAnimation(Move.small) { open.toggle() }
        plop.read(news)
    }
}

/// 나중에 보기로 내려 둔 스레드.
struct LaterList: View {
    @Environment(Plop.self) private var plop
    @Environment(\.go) private var go

    var body: some View {
        Loaded(plop.work.inbox) { inbox in
            if inbox.later.isEmpty {
                Blank(say("미뤄 둔 것이 없어요"), .history, sub: say("스레드를 길게 눌러 나중에 보기를 고르면 여기에 있다가 때가 되면 돌아와요"))
                    .frame(maxHeight: .infinity, alignment: .top)
            } else {
                Column(width: Extent.reading) {
                    ForEach(inbox.later) { chat in
                        Row(chat.title, sub: chat.need?.text ?? chat.line, note: chat.later.map { Moment.next($0) }) { go(.thread(chat.id)) }
                            lead: { PlopDesign.Mark.waiting } tail: {
                                WordButton(say("지금"), step: .sub) { plop.later(thread: chat.id, until: nil) }
                            }
                    }
                }
                .animation(Move.small, value: inbox.later.map(\.id))
            }
        }
    }
}
