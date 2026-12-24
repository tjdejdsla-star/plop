import PlopData
import PlopDesign
import PlopStore
import SwiftUI

/// 고정한 스레드와 요즘 스레드.
struct DrawerThreads: View {
    @Environment(Plop.self) private var plop

    var body: some View {
        let shelf = plop.threads.recent
        DrawerPiles(chats: shelf.value ?? [], outcomes: plop.work.outcomes, isKnown: shelf.value != nil, failed: shelf.value == nil && shelf.fault != nil) { await shelf.reload() }
    }
}

private struct DrawerPiles: View {
    private let pinned: [DrawerLine], recent: [DrawerLine]
    private let isKnown: Bool, failed: Bool
    private let again: () async -> Void
    @Environment(\.go) private var go

    init(chats: [Chat], outcomes: [Outcome], isKnown: Bool, failed: Bool, again: @escaping () async -> Void) {
        let lines = DrawerLine.all(chats, outcomes)
        (pinned, recent) = (lines.filter(\.chat.isPinned), lines.filter { !$0.chat.isPinned })
        (self.isKnown, self.failed, self.again) = (isKnown, failed, again)
    }

    var body: some View {
        if !pinned.isEmpty {
            DrawerTitle(say("고정됨")).padding(.top, 20)
            ForEach(pinned) { DrawerThread(line: $0) }
        }
        HStack {
            DrawerTitle(say("스레드"))
            Spacer()
            Button { go(.record) } label: {
                HStack(spacing: 9) {
                    Glyph(.history, 13, .medium)
                    Text(say("대화 기록")).type(.sub, .medium)
                }
                .foregroundStyle(Tone.faint)
                .frame(minHeight: Extent.touch)
                .contentShape(Rectangle())
            }
            .buttonStyle(.plain)
        }
        .padding(.top, 10)
        if failed { MissedLine(again: again) }
        // "더 보기"를 접을 때 곧바로 드러나는 앞의 줄들은 미리 놓고, 화면 밖의 것만 가까워질 때 만든다
        ForEach(recent.prefix(12)) { DrawerThread(line: $0) }
        if recent.count > 12 { LazyVStack(alignment: .leading, spacing: 0) { ForEach(recent.dropFirst(12)) { DrawerThread(line: $0) } } }
        if isKnown, recent.isEmpty { Text(say("스레드 없음")).type(.plain).foregroundStyle(Tone.faint).padding(.vertical, Space.medium) }
    }
}

/// 서랍의 스레드 한 줄에 보일 것.
struct DrawerLine: Identifiable {
    let chat: Chat
    /// 이름이 같은 스레드가 또 있을 때만: 어느 프로젝트의 것인지, 그것도 같으면 번호.
    let hint: String?
    let shows: [Show]
    var id: Int { chat.id }

    static func all(_ chats: [Chat], _ outcomes: [Outcome]) -> [DrawerLine] {
        let ends = Dictionary(outcomes.compactMap { one in one.job.map { ($0, one) } }) { first, _ in first }
        let twins = Dictionary(grouping: chats, by: \.title).filter { $0.value.count > 1 }
        return chats.map { chat in
            let same = twins[chat.title]?.filter { $0.project == chat.project } ?? []
            let hint = twins[chat.title] == nil ? nil : same.count > 1 ? [chat.project, "#\(chat.id)"].compactMap(\.self).joined(separator: " · ") : chat.project
            let isOver = chat.mark == .fresh || chat.mark == .rest
            return DrawerLine(chat: chat, hint: hint, shows: isOver ? chat.end.map { shows($0, $0.job.flatMap { ends[$0] }) } ?? [] : [])
        }
    }

    /// 스레드에 딸려 온 그림이 없으면 그 결과의 것, 그것도 없으면 만든 파일 하나.
    private static func shows(_ end: Chat.End, _ outcome: Outcome?) -> [Show] {
        let own = (end.shows.isEmpty ? outcome?.shows ?? [] : end.shows).filter { $0.kind != .audio }
        guard own.isEmpty, let outcome, outcome.isMade, outcome.file?.kind != .audio, var lead = outcome.lead, lead.kind != .audio else { return own }
        if lead.thumb == nil { lead.thumb = outcome.thumb }
        return [lead]
    }
}

@MainActor extension Chat {
    /// 서랍에서는 다 본 것에 아무 표시도 두지 않고, 나중에 보기로 한 것만 회색 점이다.
    var glance: PlopDesign.Mark { mark == .rest ? (later == nil ? .none : .waiting) : mark.sign }
}

private struct DrawerThread: View {
    let line: DrawerLine
    @State private var isOpen = false
    @Environment(Plop.self) private var plop
    @Environment(\.go) private var go
    @Environment(\.stand) private var stand

    private var chat: Chat { line.chat }

    var body: some View {
        VStack(alignment: .leading, spacing: 0) {
            Button { go(.thread(chat.id)) } label: { face }
                .buttonStyle(.plain)
                .heldMenu {
                    [[MenuItem(chat.isPinned ? say("고정 풀기") : say("맨 위에 고정"), chat.isPinned ? .unpin : .pin) { plop.pin(thread: chat.id, !chat.isPinned) }]
                        + (chat.project.map { name in [MenuItem(say("프로젝트 열기"), .project) { stand(.room(name)) }] } ?? [])]
                }
            if isOpen { DrawerShows(line: line).padding(.leading, 6).padding(.bottom, 10).transition(.opacity.combined(with: .offset(y: -6))) }
        }
        .lively(isOpen)
    }

    private var face: some View {
        HStack(spacing: Space.small) {
            VStack(alignment: .leading, spacing: 3) {
                HStack(spacing: 0) {
                    Text(chat.title).tracking(-0.16).type(.plain).foregroundStyle(Tone.strong).lineLimit(1)
                    if !line.shows.isEmpty { DrawerFold(isOpen: $isOpen) }
                }
                if let hint = line.hint { Text(hint).type(12.5).foregroundStyle(Tone.faint).lineLimit(1).truncationMode(.middle) }
            }
            .padding(.vertical, line.hint == nil ? 0 : Space.small)
            Spacer(minLength: 0)
            DrawerDraft(thread: chat.id)
            chat.glance
        }
        .padding(.trailing, 7)
        .frame(minHeight: Extent.row)
        .contentShape(Rectangle())
    }
}

/// 이름 바로 뒤의 작은 꺾쇠. 누르면 그 줄 아래에 결과의 그림이 펼쳐진다.
struct DrawerFold: View {
    @Binding var isOpen: Bool

    var body: some View {
        Button { withAnimation(.easeInOut(duration: 0.26)) { isOpen.toggle() } } label: {
            Glyph(.down, 11, .semibold).foregroundStyle(Tone.faint)
                .rotationEffect(.degrees(isOpen ? 180 : 0))
                .frame(width: 32, height: 32)
                .contentShape(Rectangle())
        }
        .buttonStyle(.plain)
        .padding(.vertical, -8)
        .feel(isOpen)
        .accessibilityLabel(isOpen ? say("결과 그림 접기") : say("결과 그림 펼치기"))
    }
}

/// 이 스레드에 쓰다 만 말이 있거나 보내지 못한 말이 있을 때.
struct DrawerDraft: View {
    let thread: Int
    @Environment(Plop.self) private var plop

    var body: some View {
        if plop.threads.unsent.contains(thread) {
            pill(say("전송 실패"))
        } else if !plop.pens[.thread(thread)].isEmpty {
            pill(say("작성 중"))
        }
    }

    private func pill(_ words: String) -> some View {
        Text(words).type(.tag).foregroundStyle(Tone.muted).padding(.horizontal, 7).padding(.vertical, 3).background(Tone.chosen, in: Capsule()).fixedSize()
    }
}

/// 펼친 줄 아래의 결과 그림들. 줄에서 내려온 선이 그림에 닿는다.
struct DrawerShows: View {
    let line: DrawerLine
    @Environment(\.go) private var go

    var body: some View {
        HStack(spacing: 6) {
            ForEach(line.shows.prefix(3)) { show in
                Button { if let job = line.chat.end?.job { go(.result(job)) } else { go(.show(show)) } } label: { picture(show) }
                    .buttonStyle(.plain)
                    .accessibilityLabel(say("\(line.chat.title) 결과"))
            }
            if line.shows.count > 3 { Text("+\(line.shows.count - 3)").type(.tag).foregroundStyle(Tone.faint).padding(.leading, 2) }
        }
        .padding(.leading, 22)
        .background(alignment: .leading) {
            Stem(rise: line.hint == nil ? 8 : 3).stroke(Tone.trace, style: StrokeStyle(lineWidth: 1, lineCap: .round))
                .frame(width: 18, height: 44)
                .accessibilityHidden(true)
        }
    }

    @ViewBuilder private func picture(_ show: Show) -> some View {
        let shape = RoundedRectangle(cornerRadius: 9, style: .continuous)
        ZStack {
            Tone.fill
            if let picture = Poster.address(show, wide: false) {
                Photo(picture, width: 66, height: 44, radius: 0, anchor: show.isSheet ? .top : .center)
            } else if let media = show.after ?? show.before {
                Photo(media.path, width: 66, height: 44, radius: 0)
            } else {
                Glyph(show.kind.icon, 16, .light).foregroundStyle(Tone.faint)
            }
        }
        .frame(width: 66, height: 44)
        .clipShape(shape)
        .overlay { shape.strokeBorder(Tone.line, lineWidth: 1) }
        .contentShape(Rectangle())
    }

    private nonisolated struct Stem: Shape {
        let rise: CGFloat

        func path(in rect: CGRect) -> Path {
            Path { path in
                let x = 0.5, y = rect.midY
                path.move(to: CGPoint(x: x, y: rect.minY - rise))
                path.addArc(tangent1End: CGPoint(x: x, y: y), tangent2End: CGPoint(x: rect.maxX, y: y), radius: 9)
                path.addLine(to: CGPoint(x: rect.maxX, y: y))
            }
        }
    }
}
