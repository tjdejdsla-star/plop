import PlopData
import PlopDesign
import PlopStore
import SwiftUI

/// 쓰는 칸 바로 위의 조용한 줄들: 막힌 까닭, 아직 못 보낸 말, 앞의 답을 기다리는 말.
struct HomeNotes: View {
    let plop: Plop
    @Environment(\.go) private var go

    var body: some View {
        VStack(spacing: 6) {
            if Taste.isMac, let words = HomeState.words(plop) { NoteLine(words) { EmptyView() } }
            if let block = plop.home.block {
                NoteLine(block.text) { GlassButton(block.fixLabel ?? say("설정 열기"), size: .small) { go(.settings(.ai)) } }
            }
            ForEach(stuck) { UnsentNote(sending: $0, plop: plop) }
            ForEach(plop.home.held) { HeldNote(held: $0, plop: plop) }
        }
        .frame(maxWidth: Extent.home)
        .padding(.horizontal, Extent.barSide)
        .animation(Move.small, value: stuck.map(\.id))
        .animation(Move.small, value: plop.home.held.map(\.id))
    }

    private var stuck: [Sending] {
        plop.home.unsent.filter { line in
            switch line.state {
            case .failed: true
            case .waiting: plop.reach != .live
            case .going, .sent: false
            }
        }
    }
}

private struct NoteLine<Tail: View>: View {
    let words: String
    let sub: String?
    let tail: Tail

    init(_ words: String, sub: String? = nil, @ViewBuilder tail: () -> Tail) {
        self.words = words
        self.sub = sub
        self.tail = tail()
    }

    var body: some View {
        HStack(spacing: Space.small) {
            VStack(alignment: .leading, spacing: 1) {
                Text(words).type(.sub, .medium).foregroundStyle(Tone.text).lineLimit(2)
                if let sub { Text(sub).type(.sub).foregroundStyle(Tone.faint).lineLimit(2) }
            }
            .frame(maxWidth: .infinity, alignment: .leading)
            tail
        }
        .padding(.leading, Space.medium + 2)
        .padding(.trailing, Space.small)
        .padding(.vertical, 6)
        .frame(minHeight: Extent.touch + 6)
        .plate()
        .transition(.opacity)
    }
}

private struct UnsentNote: View {
    let sending: Sending
    let plop: Plop

    var body: some View {
        NoteLine(sending.line.text, sub: why) {
            if isFailed { GlassButton(say("다시 보내기"), size: .small) { plop.resend(sending.id) } }
            NoteMenu {
                [
                    [MenuItem(say("쓰는 칸으로 되돌리기"), .rename) {
                        plop.pens[.home].put(sending.line.text)
                        plop.discard(sending.id)
                    }],
                    [MenuItem(say("지우기"), .trash) { plop.discard(sending.id) }],
                ]
            }
        }
    }

    private var isFailed: Bool { if case .failed = sending.state { true } else { false } }
    private var why: String { if case .failed(let why) = sending.state { why } else { say("이어지면 보내요") } }
}

/// 지금 하는 답이 끝나면 보낼 말.
private struct HeldNote: View {
    let held: Held
    let plop: Plop

    var body: some View {
        NoteLine(held.text, sub: say("앞의 답이 끝나면 보내요")) {
            GlassButton(say("지금 보내기"), size: .small) { plop.press(held: held.id, .go) }
            NoteMenu {
                [
                    [MenuItem(say("맨 앞으로"), .send) { plop.press(held: held.id, .first) }],
                    [MenuItem(say("지우기"), .trash) { plop.press(held: held.id, .drop) }],
                ]
            }
        }
    }
}

private struct NoteMenu: View {
    let groups: () -> [[MenuItem]]
    @State private var open = false

    init(_ groups: @escaping () -> [[MenuItem]]) { self.groups = groups }

    var body: some View {
        GlassButton(.dots, say("더 보기"), size: .small) { open.toggle() }.popup($open) { MenuList(groups()) }
    }
}

/// 이음이 끊겼거나 쉬는 중일 때의 한 줄. 아무 일 없으면 말이 없다.
struct HomeState: View {
    let plop: Plop
    @State private var isSlow = false

    var body: some View {
        ZStack {
            if let words = Self.words(plop) ?? (isSlow ? say("이어지는 중") : nil) {
                Text(words).type(.sub).foregroundStyle(Tone.muted).lineLimit(1).transition(.opacity)
            }
        }
        .animation(Move.small, value: plop.reach)
        .animation(Move.small, value: isSlow)
        .task(id: plop.reach) {
            isSlow = false
            guard plop.reach == .joining else { return }
            try? await Task.sleep(for: .seconds(1.5))
            isSlow = !Task.isCancelled
        }
    }

    static func words(_ plop: Plop) -> String? {
        switch plop.reach {
        case .away: return Taste.isMac ? say("plop 이 멈춰 있어요") : say("컴퓨터에 닿지 않아요")
        case .unpaired: return say("이어 둔 컴퓨터가 없어요")
        case .joining, .live: break
        }
        guard plop.work.isPaused else { return nil }
        let waiting = plop.work.going.count
        return waiting == 0 ? say("잠깐 멈춤") : say("잠깐 멈춤 · 일 \(waiting)개 기다림")
    }
}

/// 첫날: 보내 볼 말 몇 개. 누르면 쓰는 칸에 들어가고, 고쳐서 보낼 수 있다.
struct HomeStarters: View {
    let pen: Pen

    var body: some View {
        ScrollView(.horizontal) {
            GlassRow {
                ForEach(Self.words, id: \.self) { words in
                    GlassButton(words, size: .small) { pen.put(words) }
                }
            }
            .padding(.horizontal, Extent.barSide)
            .padding(.vertical, Space.tight)
        }
        .scrollIndicators(.hidden)
        .scrollClipDisabled()
        .defaultScrollAnchor(.center, for: .alignment)
        .transition(.opacity)
    }

    private static var words: [String] {
        [say("이번 주말에 갈 만한 전시를 세 곳 찾아 줘"), say("매일 아침 8시에 오늘 할 일을 알려 줘"), say("회의 적은 것을 한 장으로 정리해 줘")]
    }
}
