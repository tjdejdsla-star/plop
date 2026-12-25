import PlopData
import PlopDesign
import PlopStore
import SwiftUI

/// 쓰는 칸 바로 위의 조용한 줄들: 막힌 까닭, 아직 못 보낸 말, 앞의 답을 기다리는 말.
public struct HomeNotes: View {
    private let plop: Plop
    private let tellsState: Bool
    @Environment(\.go) private var go
    @Environment(\.isTour) private var isTour
    @Environment(\.barMost) private var most

    /// tellsState 를 끄면 멈춰 있다거나 쉬는 중이라는 말은 하지 않는다. 그 말을 할 자리가 따로 있는 판에서.
    public init(plop: Plop, tellsState: Bool = true) {
        self.plop = plop
        self.tellsState = tellsState
    }

    public var body: some View {
        VStack(spacing: 6) {
            if Taste.isMac, tellsState, let words = HomeState.words(plop) { NoteLine(words) { EmptyView() } }
            if isTour {
                NoteLine(say("둘러보는 중이에요")) { GlassButton(say("잇기"), size: .small) { go(.pair) } }
            } else if !Taste.isMac, plop.reach == .unpaired {
                NoteLine(say("컴퓨터에서 연결을 끊었어요")) { GlassButton(say("다시 잇기"), size: .small) { go(.pair) } }
            }
            if let block = plop.home.block {
                NoteLine(block.text) { GlassButton(block.fixLabel ?? say("설정 열기"), size: .small) { go(.settings(.ai)) } }
            }
            ForEach(stuck) { UnsentNote(sending: $0, plop: plop) }
            ForEach(queued.prefix(Self.most)) { HeldNote(held: $0, isAlone: queued.count == 1, plop: plop) }
            if queued.count > Self.most {
                Text(say("\(queued.count - Self.most)개 더 기다려요")).type(.sub).foregroundStyle(Tone.faint)
            }
        }
        .frame(maxWidth: most)
        .padding(.horizontal, Extent.barSide)
        .animation(Move.small, value: stuck.map(\.id))
        .animation(Move.small, value: queued.map(\.id))
    }

    /// 한도가 길면 받아 둔 말이 쌓인다. 물방울을 덮지 않을 만큼만 놓는다.
    private static let most = 3
    private var queued: [Held] { plop.home.queued }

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

/// AI 를 쓸 수 없어 본체가 받아 둔 말. 다시 쓸 수 있게 되면 저절로 간다.
private struct HeldNote: View {
    let held: Held
    let isAlone: Bool
    let plop: Plop

    var body: some View {
        NoteLine(held.text, sub: why) {
            if !isWaiting { GlassButton(say("다시 보내기"), size: .small) { plop.press(held: held.id, .go) } }
            NoteMenu {
                let first = [MenuItem(say("맨 앞으로"), .send) { plop.press(held: held.id, .first) }]
                let drop = [MenuItem(say("지우기"), .trash) { plop.press(held: held.id, .drop) }]
                return isWaiting && !isAlone ? [first, drop] : [drop]
            }
        }
    }

    private var isWaiting: Bool { held.state == .wait }
    private var why: String {
        guard isWaiting else { return held.note ?? say("보내지 못했어요") }
        return switch held.cause {
        case .limit: say("한도가 풀리면 보내요")
        case .noAI, .join: say("AI 를 쓸 수 있게 되면 보내요")
        case .offline, .restart, nil: say("곧 차례로 보내요")
        }
    }
}

private struct NoteMenu: View {
    let groups: () -> [[MenuItem]]

    init(_ groups: @escaping () -> [[MenuItem]]) { self.groups = groups }

    var body: some View {
        Menu { MenuLines(groups()) } label: { Glyph(.dots, 14).foregroundStyle(Tone.muted).frame(width: 32, height: 32).contentShape(Rectangle()) }
            .buttonStyle(.plain)
            .menuIndicator(.hidden)
            .fixedSize()
            .help(say("더 보기"))
            .accessibilityLabel(say("더 보기"))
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
            guard Taste.isMac, plop.reach == .joining else { return }
            try? await Task.sleep(for: .seconds(1.5))
            isSlow = !Task.isCancelled
        }
    }

    static func words(_ plop: Plop) -> String? {
        // 폰에서는 이어지지 않은 것을 머리줄과 서랍이 말한다
        if Taste.isMac, plop.reach == .away { return say("plop 이 멈춰 있어요") }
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
