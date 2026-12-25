import PDFKit
import PlopData
import PlopDesign
import PlopStore
import PlopText
import QuickLook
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
                StageFault(words: fault.fileLine) { await load() }
            } else {
                Opening()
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
        #if os(iOS)
        view.backgroundColor = UIColor(Tone.fill)
        #endif
        return view
    }
}

/// 글. 글 안에서 찾을 수 있다.
struct TextStage: View {
    let media: Media
    /// 파일의 이름. 끝을 보고 글인지 코드인지 안다.
    var name: String?
    /// 무엇의 글인지. 글이 같은 제목으로 시작하면 보이지 않는다.
    let title: String?
    /// 글 끝에서 원래 파일을 열 수 있게 할 때.
    var source: Show?
    @Binding var isFinding: Bool
    @Environment(Plop.self) private var plop
    @State private var reading: FileWords?
    @State private var fault: Fault?
    @State private var finder = Finder()
    @State private var word = ""
    @State private var focus = false

    var body: some View {
        VStack(spacing: 0) {
            if isFinding { bar }
            switch reading {
            case .writing(let writing): page(writing)
            case .raw(let pieces): RawPage(pieces: pieces)
            case .some(.none): sealed.frame(maxHeight: .infinity)
            case nil:
                if let fault {
                    StageFault(words: fault.fileLine) { await load() }.frame(maxHeight: .infinity)
                } else {
                    TextWait().frame(maxHeight: .infinity, alignment: .top)
                }
            }
        }
        .background { Button("") { isFinding = true }.keyboardShortcut("f").opacity(0).accessibilityHidden(true) }
        .onChange(of: isFinding) { focus = isFinding }
        .onChange(of: word) { if case .writing(let writing) = reading { finder.look(for: word, in: writing) } }
        .task(id: media) { await load() }
    }

    /// 글이 아니라 여기서는 못 보는 파일.
    @ViewBuilder private var sealed: some View {
        #if os(macOS)
        if let source { SealedFile(show: source) } else { cannot }
        #else
        cannot
        #endif
    }

    private var cannot: some View { Blank(say("이 파일은 글로 미리 볼 수 없어요. 내려받아 여세요."), .text) }

    private func page(_ writing: Writing) -> some View {
        Page(writing, title: title, finder: finder) {
            #if os(macOS)
            if let source { OpenFile(show: source).padding(.top, 20) }
            #endif
        }
        .textLook(look)
    }

    private var look: Look {
        #if os(macOS)
        source == nil ? .sheet : .paper
        #else
        .sheet
        #endif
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
        do throws(Fault) { reading = await FileWords.open(try await plop.media.data(media.writing), name: name) } catch { fault = error }
    }
}

#if os(macOS)
/// 파일을 받아 시스템의 미리보기로 연다.
private struct OpenFile: View {
    let show: Show
    @State private var file: URL?
    @Environment(Plop.self) private var plop

    var body: some View {
        DeskPill(say("파일 열기")) { Task { file = await plop.file(of: show) } }.quickLookPreview($file)
    }
}

/// 살펴보기 칸에서 미리 볼 수 없는 파일: 이름과 여는 단추.
private struct SealedFile: View {
    let show: Show
    @State private var file: URL?
    @Environment(Plop.self) private var plop

    var body: some View {
        DeskEmpty(show.name ?? say("파일"), .file, say("파일 열기")) { Task { file = await plop.file(of: show) } }.quickLookPreview($file)
    }
}
#endif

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

/// 결과 화면 안에 펼쳐 두는 온 글.
struct DocInline: View {
    let show: Show
    /// 화면 위에 이미 적힌 요약. 글이 같은 말로 시작하면 되풀이하지 않는다.
    let told: String?
    /// 글이 제 이름을 모를 때(파일 그대로) 부르는 이름. 본체가 덩이로 준 글에는 이름이 들어 있다.
    let name: String?
    @Environment(Plop.self) private var plop
    @State private var writing: Writing?
    @State private var fault: Fault?

    var body: some View {
        LazyVStack(alignment: .leading, spacing: 0) {
            if let writing {
                if let title = writing.title, title != told {
                    // 글줄은 줄 높이 안에 위아래로 조금씩 비워 두었으므로 그만큼 뺀다
                    Text(title).type(.body, .semibold).foregroundStyle(Tone.strong).fixedSize(horizontal: false, vertical: true).padding(.bottom, pick(7, 6))
                }
                Blocks(writing)
            } else if fault != nil {
                MissedLine { await load() }
            } else {
                PlopDesign.Mark.running
            }
        }
        .textLook(.document)
        .textSelection(.enabled)
        .frame(maxWidth: .infinity, alignment: .leading)
        .task(id: show.id) { await load() }
    }

    private func load() async {
        guard let media = show.media else { return }
        fault = nil
        do throws(Fault) {
            var read = await Writing.open(try await plop.media.data(media.writing))
            read.title = read.title ?? name
            writing = read.without([told].compactMap(\.self))
        } catch { fault = error }
    }
}

nonisolated extension Writing {
    /// 맨 앞에서 이미 적힌 말을 되풀이하는 덩이를 뺀다.
    func without(_ told: [String]) -> Writing {
        let told = Set((told + [title].compactMap(\.self)).map(Self.bare))
        return Writing(title: title, blocks: Array(blocks.drop { block in
            switch block.body {
            case .heading, .paragraph: told.contains(Self.bare(block.plain))
            default: false
            }
        }))
    }

    private static func bare(_ text: String) -> String { text.filter { !$0.isWhitespace } }
}

nonisolated extension Writing {
    /// 본체가 덩이로 나눠 준 글이면 그대로, 아니면 마크다운으로 읽는다.
    @concurrent static func open(_ bytes: Data) async -> Writing {
        if bytes.first == UInt8(ascii: "{"), let json = JSON(reading: bytes), !json["blocks"].isNull {
            let blocks = json["blocks"].list
            if blocks.count == 1, let sheet = blocks[0]["text"].text.flatMap(Commas.table) { return Writing(sheet) }
            return Writing(served: json)
        }
        let text = bytes.words
        return Writing(Commas.table(text) ?? text)
    }
}
