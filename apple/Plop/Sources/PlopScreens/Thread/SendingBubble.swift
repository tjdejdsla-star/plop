import ImageIO
import PlopData
import PlopDesign
import PlopStore
import SwiftUI

/// 보내는 중이거나 아직 못 보낸 내 말. 바로 보이고, 안 되면 그 아래에 까닭과 할 수 있는 것 둘.
struct SendingBubble: View {
    let sending: Sending
    let plop: Plop
    /// 못 보낸 말을 되돌려 놓을 쓰는 칸. 안 주면 그 말이 간 스레드의 것.
    var target: Target?
    @Environment(\.go) private var go
    @Environment(\.thud) private var thud
    @Environment(\.launch) private var launch

    private var line: PlopData.Line { sending.line }

    var body: some View {
        let (quote, words) = Item.Said.parts(line.text)
        let pictures = line.files.filter { $0.type.hasPrefix("image/") }
        VStack(alignment: .trailing, spacing: 7) {
            if !pictures.isEmpty { SentPictures(files: pictures) }
            if pictures.isEmpty || !words.isEmpty {
                MyWords(quote: quote, text: words)
                    .minePlate()
                    .opacity(ink)
                    .animation(Move.small, value: ink)
                    .bubbleMenu(words, isMine: true, note: nil) { groups(words) }
            }
            if line.files.count > pictures.count { TailNote(say("붙인 것 \(line.files.count - pictures.count)개"), .clip) }
            switch sending.state {
            case .failed(let why): NotSent(why: why, line: line, pen: plop.pens[target ?? line.thread.map(Target.thread) ?? .home], plop: plop)
            case .waiting where plop.reach != .live: TailNote(say("이어지면 보내요"), .history)
            default: EmptyView()
            }
        }
        .padding(.leading, pick(0, TalkSize.mine))
        .frame(maxWidth: .infinity, alignment: .trailing)
        .padding(.trailing, -TalkSize.out)
        .modifier(Rising(since: hasFailed ? nil : line.at))
        .onAppear { if !hasFailed { launch?.mark(words, line.at) } }
    }

    private var hasFailed: Bool { if case .failed = sending.state { true } else { false } }

    private var ink: Double {
        switch sending.state {
        case .failed: 0.65
        case .going, .waiting: 0.88
        case .sent: 1
        }
    }

    private func groups(_ words: String) -> [[MenuItem]] {
        let own = Array(BubbleHand.words(words, plop, go, thud) {}.dropLast())
        guard case .failed = sending.state else { return [own] }
        return [own, [MenuItem(say("지우기"), .trash) { plop.discard(sending.id) }]]
    }
}

/// 못 보낸 까닭과, 쓰는 칸으로 되돌리기와 다시 보내기.
struct NotSent: View {
    let why: String
    let line: PlopData.Line
    let pen: Pen
    let plop: Plop
    /// 되돌린 뒤에 할 것. 새 스레드는 처음 화면으로 돌아간다.
    var restored: () -> Void = {}
    /// 쓰던 글이 있어 되돌리지 못했다.
    @State private var isBlocked = false
    @Environment(\.thud) private var thud

    var body: some View {
        VStack(alignment: .trailing, spacing: 0) {
            Text(isBlocked && !pen.isEmpty ? say("작성 중인 메시지 있음") : why)
                .type(.tag, .regular).foregroundStyle(Tone.faint).multilineTextAlignment(.trailing).fixedSize(horizontal: false, vertical: true)
            ViewThatFits(in: .horizontal) {
                HStack(spacing: 16) { buttons }.fixedSize()
                VStack(alignment: .trailing, spacing: 0) { buttons }
            }
        }
        .padding(.trailing, 6)
    }

    @ViewBuilder private var buttons: some View {
        button(say("입력창으로"), .medium, Tone.muted) {
            isBlocked = !pen.restore(line)
            guard !isBlocked else { return }
            plop.discard(line.id)
            restored()
        }
        .accessibilityHint(say("글·첨부 가져오기"))
        // 하던 일을 바꾸려던 말은 막 끝나는 참이면 본체가 받지 않는다. 그때는 끝난 뒤에 이어 할 말로 보낸다
        let isChange = line.change != nil
        button(isChange ? say("끝나면 이어서") : say("다시 보내기"), .semibold, Tone.strong) { plop.resend(line.id, later: isChange) }
    }

    private func button(_ words: String, _ weight: Font.Weight, _ tone: Color, _ action: @escaping () -> Void) -> some View {
        Button { thud(); action() } label: { Text(words).type(.tag, weight).foregroundStyle(tone).frame(minHeight: pick(30, 44)).contentShape(Rectangle()) }.buttonStyle(.plain)
    }
}

/// 함께 보낸 그림들의 작은 모습.
private struct SentPictures: View {
    let files: [PlopData.Line.Attachment]
    @State private var faces: [CGImage] = []

    var body: some View {
        HStack(spacing: 6) {
            ForEach(faces.indices, id: \.self) { index in
                Image(decorative: faces[index], scale: 1).resizable().scaledToFill()
                    .frame(width: 68, height: 68)
                    .overlay {
                        if index == Self.most - 1, files.count > Self.most {
                            Color.black.opacity(0.42)
                            Text(verbatim: "+\(files.count - Self.most)").type(16, .medium).foregroundStyle(.white)
                        }
                    }
                    .clipShape(RoundedRectangle(cornerRadius: 12, style: .continuous))
            }
        }
        .frame(minHeight: 68)
        .accessibilityElement()
        .accessibilityLabel(say("붙인 것 \(files.count)개"))
        .task { faces = await Self.draw(Array(files.prefix(Self.most))) }
    }

    private nonisolated static let most = 4

    @concurrent private nonisolated static func draw(_ files: [PlopData.Line.Attachment]) async -> [CGImage] {
        files.compactMap { file in
            Attach.thumb(file).flatMap { CGImageSourceCreateWithData($0 as CFData, nil) }.flatMap { CGImageSourceCreateImageAtIndex($0, 0, nil) }
        }
    }
}
