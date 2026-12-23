import SwiftUI

/// 길게 이어지는 출력. 오는 대로 화면 밖에서 읽고, 쌓인 것은 한꺼번에 보인다.
///
///     @State private var output = Output()
///     output.add(piece)      // 새로 온 조각
///     Log(output)            // 맨 아래를 따라간다. 위로 굴리면 멈춰 선다
@Observable
public final class Output {
    private(set) var chunks: [Ansi.Chunk] = []

    /// 위로 올라가 읽는 동안에는 오래된 줄도 두어, 읽던 줄이 움직이지 않게 한다.
    @ObservationIgnored var isRead = false

    @ObservationIgnored private let desk: Desk
    @ObservationIgnored private var waiting: [String?] = []
    @ObservationIgnored private var work: Task<Void, Never>?

    /// `most` 줄이 넘으면 오래된 줄부터 버린다. 올라가 읽는 동안에는 다섯 배까지 둔다.
    public init(_ text: String = "", most: Int = 20_000) {
        desk = Desk(most: most)
        if !text.isEmpty { add(text) }
    }

    public var isEmpty: Bool { chunks.isEmpty }

    public func add(_ piece: String) {
        guard !piece.isEmpty else { return }
        waiting.append(piece)
        run()
    }

    public func clear() {
        waiting = [nil]
        run()
    }

    /// 지금까지 온 것의 글.
    public func text() async -> String { await desk.text() }

    public func settled() async { await work?.value }

    private func run() {
        guard work == nil else { return }
        work = Task {
            while !waiting.isEmpty {
                let now = waiting
                waiting = []
                chunks = await desk.take(now, keeping: isRead)
                // 조각이 쏟아질 때 한 조각마다 다시 그리지 않는다
                try? await Task.sleep(for: .milliseconds(30))
            }
            work = nil
        }
    }

    private actor Desk {
        private var ansi: Ansi
        private let most: Int

        init(most: Int) {
            self.most = max(most, Ansi.step * 2)
            ansi = Ansi(most: self.most)
        }

        func take(_ pieces: [String?], keeping: Bool) -> [Ansi.Chunk] {
            ansi.most = keeping ? most * 5 : most
            for piece in pieces { if let piece { ansi.add(piece) } else { ansi = Ansi(most: most) } }
            return ansi.chunks.count == 1 && ansi.chunks[0].lines == [[]] ? [] : ansi.chunks
        }

        func text() -> String { ansi.plain }
    }
}

/// 터미널에 찍힌 글을 보는 칸.
public struct Log: View {
    private let output: Output

    public init(_ output: Output) { self.output = output }

    public var body: some View { Lines(output: output).typeset() }

    private struct Lines: View {
        let output: Output
        @Environment(\.setting) private var setting
        @State private var place = ScrollPosition(edge: .bottom)
        /// 맨 아래를 따라가는 중인가
        @State private var follows = true

        private struct Spot: Equatable {
            let top, left, height, room: CGFloat

            init(_ g: ScrollGeometry) {
                top = g.visibleRect.minY
                left = max(0, g.contentSize.height + g.contentInsets.bottom - g.visibleRect.maxY)
                height = g.contentSize.height
                room = g.containerSize.height
            }
        }

        var body: some View {
            ScrollView {
                VStack(alignment: .leading, spacing: 0) {
                    // 줄 수가 다른 마지막 묶음을 섞으면 안 보이는 곳의 높이를 잘못 어림해 끝이 흔들린다
                    LazyVStack(alignment: .leading, spacing: 0) {
                        ForEach(output.chunks.dropLast()) { LogRows(chunk: $0, setting: setting).equatable() }
                    }
                    if let last = output.chunks.last { LogRows(chunk: last, setting: setting).equatable().id(last.id) }
                }
                .padding(setting.em(0.9))
                .frame(maxWidth: .infinity, alignment: .leading)
            }
            .defaultScrollAnchor(.bottom, for: .initialOffset)
            .defaultScrollAnchor(follows ? .bottom : .top, for: .sizeChanges)
            .scrollPosition($place)
            .onScrollGeometryChange(for: Spot.self, of: Spot.init) { was, now in follow(was, now) }
            .onChange(of: output.chunks) { if follows { place.scrollTo(edge: .bottom) } }
            .onChange(of: follows) { output.isRead = !follows }
            .onDisappear { output.isRead = false }
            .overlay(alignment: .bottom) {
                // 굴리는 도중에 만들면 그 한 장이 늦어져, 미리 만들어 감춰 둔다
                More(Words.bottom) {
                    follows = true
                    place.scrollTo(edge: .bottom)
                }
                .padding(.bottom, 12)
                .opacity(follows ? 0 : 1)
                .disabled(follows)
                .accessibilityHidden(follows)
            }
            .animation(.easeOut(duration: 0.15), value: follows)
            .background(setting.look.paper)
        }

        /// 바퀴 달린 마우스와 막대로 굴릴 때는 손짓이 오지 않아, 높이는 그대로인데 자리만 움직였는지로 안다.
        private func follow(_ was: Spot, _ now: Spot) {
            let moved = now.height == was.height && now.room == was.room ? now.top - was.top : 0
            // 저절로 내려가는 중에도 화면의 점에 맞추느라 반 포인트쯤 되돌아가기도 한다
            if now.left < 4 || moved > 0 && now.left < 12 { follows = true } else if moved < -0.6 { follows = false }
            // 칸의 크기가 바뀌는 차례에는 옮겨지지 않아 다음 차례에 맞춘다
            if follows, now.room != was.room { Task { place.scrollTo(edge: .bottom) } }
        }
    }
}

private struct LogRows: View, Equatable {
    let chunk: Ansi.Chunk
    let setting: Setting

    nonisolated static func == (a: LogRows, b: LogRows) -> Bool { a.chunk == b.chunk && a.setting == b.setting }

    var body: some View { MonoBox(text: Weave(strands: strands), wide: nil) }

    private var strands: [Strand] {
        var out: [Strand] = []
        for (i, line) in chunk.lines.enumerated() {
            if i > 0 { out.append(Strand(text: "\n", face: setting.mono, tone: .text)) }
            out += line.map(dress)
        }
        return out
    }

    private func dress(_ span: Ansi.Span) -> Strand {
        let s = span.style
        let tone: Tone = switch s.shade {
        case .strong: .ink
        case .normal: s.bold ? .ink : .text
        case .soft: .soft
        case .faint: .faint
        }
        return Strand(text: span.text, face: setting.mono.with(s.bold || s.shade == .strong ? .semibold : .regular), tone: s.dim ? .faint : tone, washed: s.inverse)
    }
}
