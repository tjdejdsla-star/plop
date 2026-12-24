import PDFKit
import PlopData
import PlopDesign
import PlopStore
import PlopText
import SwiftUI

/// PDF. 시스템의 보기를 그대로 쓴다(쪽 넘기기, 키우기, 글 고르기가 함께 온다).
struct PaperStage: View {
    let media: Media
    @Environment(Plop.self) private var plop
    @State private var paper: PDFDocument?
    @State private var fault: Fault?

    var body: some View {
        ZStack {
            if let paper {
                PaperFrame(paper: paper)
            } else if let fault {
                Blank(fault.line, .retry) { GlassButton(say("다시 해 보기"), .retry) { Task { await load() } } }
            } else {
                Skeleton(height: 360, radius: Round.large).frame(maxWidth: 280)
            }
        }
        .task(id: media) { await load() }
    }

    private func load() async {
        fault = nil
        do throws(Fault) {
            paper = PDFDocument(data: try await plop.media.data(media))
            if paper == nil { fault = .refused(status: 0, say: say("PDF 를 읽지 못했어요")) }
        } catch { fault = error }
    }
}

#if os(macOS)
private struct PaperFrame: NSViewRepresentable {
    let paper: PDFDocument
    func makeNSView(context: Context) -> PDFView { PDFView.plain() }
    func updateNSView(_ view: PDFView, context: Context) { if view.document !== paper { view.document = paper } }
}
#else
private struct PaperFrame: UIViewRepresentable {
    let paper: PDFDocument
    func makeUIView(context: Context) -> PDFView { PDFView.plain() }
    func updateUIView(_ view: PDFView, context: Context) { if view.document !== paper { view.document = paper } }
}
#endif

private extension PDFView {
    static func plain() -> PDFView {
        let view = PDFView()
        view.autoScales = true
        view.displayMode = .singlePageContinuous
        view.backgroundColor = .clear
        return view
    }
}

/// 글. 글 안에서 찾을 수 있다.
struct TextStage: View {
    let media: Media
    /// 무엇의 글인지. 글이 같은 제목으로 시작하면 보이지 않는다.
    let title: String?
    @Binding var isFinding: Bool
    @Environment(Plop.self) private var plop
    @State private var writing: Writing?
    @State private var fault: Fault?
    @State private var finder = Finder()
    @State private var word = ""
    @State private var focus = false

    var body: some View {
        VStack(spacing: 0) {
            if isFinding { bar }
            if let writing {
                Page(writing, title: title, finder: finder).textLook(.paper)
            } else if let fault {
                Blank(fault.line, .retry) { GlassButton(say("다시 해 보기"), .retry) { Task { await load() } } }.frame(maxHeight: .infinity)
            } else {
                TextWait().frame(maxHeight: .infinity, alignment: .top)
            }
        }
        .background { Button("") { isFinding = true }.keyboardShortcut("f").opacity(0).accessibilityHidden(true) }
        .onChange(of: isFinding) { focus = isFinding }
        .onChange(of: word) { if let writing { finder.look(for: word, in: writing) } }
        .task(id: media) { await load() }
    }

    private var bar: some View {
        HStack(spacing: Space.small) {
            Field($word, say("글에서 찾기"), .search, focus: $focus) { finder.next() }
            if !word.isEmpty {
                Text(finder.hits.isEmpty ? say("없음") : "\(finder.index + 1) / \(finder.hits.count)").type(.sub).foregroundStyle(Tone.faint).monospacedDigit()
            }
            GlassGroup {
                GlassButton(.back, say("앞의 것")) { finder.previous() }
                GlassButton(.next, say("다음 것"), keys: "⏎") { finder.next() }
            }
            .disabled(finder.hits.isEmpty)
            GlassButton(.close, say("찾기 닫기")) {
                word = ""
                isFinding = false
            }
        }
        .padding(.horizontal, Space.side)
        .padding(.bottom, Space.small)
        .onKeyPress(.escape) {
            word = ""
            isFinding = false
            return .handled
        }
    }

    private func load() async {
        fault = nil
        do throws(Fault) { writing = await Writing.open(try await plop.media.data(media.writing)) } catch { fault = error }
    }
}

/// 글이 오는 동안의 자리.
private struct TextWait: View {
    var body: some View {
        VStack(alignment: .leading, spacing: Space.medium) {
            Skeleton(width: 200, height: 20)
            ForEach([1, 0.92, 0.97, 0.6], id: \.self) { share in
                Skeleton(height: 12).scaleEffect(x: share, anchor: .leading)
            }
        }
        .frame(maxWidth: Extent.reading)
        .padding(Space.wide)
    }
}

/// 결과 화면 안에 바로 펼쳐 두는 글. 길면 앞부분만 보이고 눌러서 온 글을 연다.
struct DocInline: View {
    let show: Show
    @Environment(Plop.self) private var plop
    @Environment(\.go) private var go
    @State private var writing: Writing?

    var body: some View {
        VStack(alignment: .leading, spacing: 0) {
            if let writing {
                Snippet(writing, lines: 40)
                WordButton(say("크게 보기"), .next, step: .sub) { go(.show(show)) }
            } else {
                Skeleton(height: 120, radius: Round.medium)
            }
        }
        .frame(maxWidth: .infinity, alignment: .leading)
        .task(id: show.id) {
            guard let media = show.media, let bytes = try? await plop.media.data(media.writing) else { return }
            writing = await Writing.open(bytes)
        }
    }
}

nonisolated extension Writing {
    /// 본체가 덩이로 나눠 준 글이면 그대로, 아니면 마크다운으로 읽는다.
    @concurrent static func open(_ bytes: Data) async -> Writing {
        if bytes.first == UInt8(ascii: "{"), let json = JSON(reading: bytes), !json["blocks"].isNull {
            let blocks = json["blocks"].list
            if blocks.count == 1, let sheet = blocks[0]["text"].text.flatMap(Commas.table) { return Writing(sheet) }
            return Writing(served: json)
        }
        if let sheet = Commas.table(String(decoding: bytes, as: UTF8.self)) { return Writing(sheet) }
        return Writing(bytes: bytes)
    }
}
