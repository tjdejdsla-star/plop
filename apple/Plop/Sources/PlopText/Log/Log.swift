import SwiftUI

/// 길게 이어지는 출력. 오는 대로 화면 밖에서 읽고, 쌓인 것은 한꺼번에 보인다.
///
///     @State private var output = Output()
///     output.add(piece)      // 새로 온 조각
///     Log(output)            // 맨 아래를 따라간다. 위로 굴리면 멈춰 선다
@Observable
public final class Output {
    private(set) var chunks: [Ansi.Chunk] = []

    @ObservationIgnored private let desk: Desk
    @ObservationIgnored private var waiting: [String?] = []
    @ObservationIgnored private var work: Task<Void, Never>?

    /// `most` 줄이 넘으면 오래된 줄부터 버린다.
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
                chunks = await desk.take(now)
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
            self.most = most
            ansi = Ansi(most: most)
        }

        func take(_ pieces: [String?]) -> [Ansi.Chunk] {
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
        @State private var isTouched = false

        var body: some View {
            ScrollView {
                LazyVStack(alignment: .leading, spacing: 0) {
                    ForEach(output.chunks) { LogRows(chunk: $0, setting: setting).equatable() }
                }
                .textSelection(.enabled)
                .padding(setting.em(0.9))
                .frame(maxWidth: .infinity, alignment: .leading)
            }
            .defaultScrollAnchor(.bottom, for: .initialOffset)
            .scrollPosition($place)
            .onScrollPhaseChange { _, phase in isTouched = phase == .interacting || phase == .decelerating || phase == .tracking }
            .onScrollGeometryChange(for: CGFloat.self) { max(0, $0.contentSize.height + $0.contentInsets.bottom - $0.visibleRect.maxY) } action: { _, left in
                if left < 12 { follows = true } else if isTouched { follows = false }
            }
            .onChange(of: output.chunks) { if follows { place.scrollTo(edge: .bottom) } }
            .overlay(alignment: .bottom) {
                if !follows {
                    More(Words.bottom) {
                        follows = true
                        place.scrollTo(edge: .bottom)
                    }
                    .padding(.bottom, 12)
                    .transition(.opacity)
                }
            }
            .animation(.easeOut(duration: 0.15), value: follows)
            .background(setting.look.paper)
        }
    }
}

private struct LogRows: View, Equatable {
    let chunk: Ansi.Chunk
    let setting: Setting

    nonisolated static func == (a: LogRows, b: LogRows) -> Bool { a.chunk == b.chunk && a.setting == b.setting }

    var body: some View {
        Text(text)
            .line(setting.codeLine, setting.mono)
            .frame(maxWidth: .infinity, alignment: .leading)
    }

    private var text: AttributedString {
        var out = AttributedString()
        for (i, line) in chunk.lines.enumerated() {
            if i > 0 { out += AttributedString("\n") }
            for span in line { out += dress(span) }
        }
        return out
    }

    private func dress(_ span: Ansi.Span) -> AttributedString {
        var part = AttributedString(span.text)
        let look = setting.look, s = span.style
        part.font = setting.mono.with(s.bold || s.shade == .strong ? .semibold : .regular).font
        let tone: Color = switch s.shade {
        case .strong: look.ink
        case .normal: s.bold ? look.ink : look.text
        case .soft: look.soft
        case .faint: look.faint
        }
        part.foregroundColor = s.dim ? look.faint : tone
        if s.inverse { part.backgroundColor = look.mark }
        return part
    }
}
