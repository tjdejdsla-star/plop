import PlopData
import PlopDesign
import PlopStore
import PlopText
import SwiftUI

/// 작업 폴더를 훑는 자리.
public struct FolderView: View {
    private let path: String
    private let root: String

    /// root 는 프로젝트 이름이나 "thread:번호". 빈 글이면 작업 폴더 전체.
    public init(_ path: String, in root: String) {
        self.path = path
        self.root = root
    }

    public var body: some View { Leaf(Root(root).name, .plain) { FileTree(root: root, open: path) } }
}

/// 파일 하나를 보고 고치는 자리.
public struct PageView: View {
    private let path: String
    private let root: String
    @Environment(Plop.self) private var plop
    @Environment(\.go) private var go
    @State private var paper: Paper?
    @State private var finder: Finder?

    public init(_ path: String, in root: String) {
        self.path = path
        self.root = root
    }

    public var body: some View {
        Leaf(name, .side, kicker: Root(root).name, width: .infinity) {
            if let paper { PaperView(paper: paper, finder: $finder) } else { waiting }
        } tail: {
            if let paper { PaperTail(paper: paper, finder: $finder) { plop.give(path, in: root, go) } }
        }
        .task {
            let new = plop.files.paper(path, in: root)
            paper = new
            await new.load()
        }
    }

    private var name: String { path.split(separator: "/").last.map(String.init) ?? path }
    private var waiting: some View { SkeletonRows(6, tall: false).frame(maxHeight: .infinity, alignment: .top) }
}

/// 위 막대의 단추: 고치기와 남기기, 찾기, 보내기, 이 파일로 맡기기.
private struct PaperTail: View {
    let paper: Paper
    @Binding var finder: Finder?
    let give: () -> Void
    @Environment(Plop.self) private var plop

    var body: some View {
        if paper.isEditing {
            BarButton(.close, say("그만두기")) { paper.drop() }
            BarButton(.check, say("남기기"), keys: "⌘S") { save(paper) }.keyboardShortcut("s").disabled(!paper.isChanged || paper.isSaving)
        } else {
            if paper.isText {
                BarButton(.search, say("이 파일에서 찾기"), keys: "⌘F") { finder = finder == nil ? Finder() : nil }.keyboardShortcut("f")
                BarButton(.rename, say("고치기"), keys: "⌘E") { paper.edit() }.keyboardShortcut("e")
            }
            BarButton(.share, say("다른 앱으로 보내기")) { Task { if let show = paper.show { await Sender.send(show, plop) } } }
            BarButton(.write, say("이 파일로 맡기기"), action: give)
        }
    }

    private func save(_ paper: Paper) {
        Task { if let why = await paper.save() { plop.remark(why) } }
    }
}

extension Paper {
    var isText: Bool { page?.kind == "text" }
}

/// 파일의 속.
private struct PaperView: View {
    @Bindable var paper: Paper
    @Binding var finder: Finder?
    @Environment(Plop.self) private var plop
    @Environment(\.go) private var go

    var body: some View {
        if let fault = paper.fault {
            Blank(fault.line, .file) { GlassButton(say("다시 해 보기"), .retry) { Task { await paper.load() } } }
        } else if paper.isEditing {
            CodeField(text: $paper.text)
                .bottomBar { if paper.isBehind { PaperBehind(paper: paper) } }
        } else if let page = paper.page {
            shown(page)
        } else {
            SkeletonRows(6, tall: false).frame(maxHeight: .infinity, alignment: .top)
        }
    }

    @ViewBuilder private func shown(_ page: PlopData.Page) -> some View {
        if paper.isText {
            PaperPage(text: page.text, name: paper.name, finder: $finder)
        } else if page.kind == "image", let media = paper.show?.media {
            GeometryReader { space in
                Photo(media.path, width: space.size.width - Space.side * 2, height: space.size.height - Space.side * 2, fit: .fit, words: paper.name)
                    .padding(Space.side)
            }
        } else {
            Blank(paper.name, FileKind(paper.name).icon, sub: page.kind == "large" ? say("너무 커서 여기서는 열지 않아요") : say("여기서는 볼 수 없는 파일이에요")) {
                if let show = paper.show { opener(show) }
            }
        }
    }

    @ViewBuilder private func opener(_ show: Show) -> some View {
        if show.kind == .file {
            GlassButton(say("다른 앱으로 보내기"), .share) { Task { await Sender.send(show, plop) } }
        } else {
            GlassButton(say("크게 보기"), .widen) { go(.show(show)) }
        }
    }
}

/// 고치는 사이 다른 데서 먼저 바뀌었을 때. 덮을지 새로 읽을지는 사람이 고른다.
struct PaperBehind: View {
    let paper: Paper
    @Environment(Plop.self) private var plop

    var body: some View {
        Card {
            Confirm(say("고치는 사이 다른 데서 먼저 바뀌었어요"), yes: say("내 것으로 남기기")) {
                Task { if let why = await paper.save(over: true) { plop.remark(why) } }
            } no: {
                Task { await paper.reread() }
            }
        }
        .frame(maxWidth: Extent.reading)
        .padding(.horizontal, Space.side)
        .padding(.bottom, Space.medium)
    }
}

/// 글과 코드. 마크다운은 글로 앉히고, 나머지는 줄 번호가 있는 코드로.
private struct PaperPage: View {
    let text: String
    let name: String
    @Binding var finder: Finder?
    @State private var writing: Writing?
    @State private var word = ""
    @State private var typing = true

    var body: some View {
        Group {
            if let writing {
                if writing.isEmpty { Blank(say("빈 파일이에요"), .file) } else { PlopText.Page(writing, finder: finder) }
            } else {
                SkeletonRows(6, tall: false).frame(maxHeight: .infinity, alignment: .top)
            }
        }
        .topBar { if let finder { bar(finder) } }
        .task(id: text) {
            writing = await Self.read(text, name)
            if let finder, let writing { finder.look(for: word, in: writing) }
        }
    }

    private func bar(_ finder: Finder) -> some View {
        HStack(spacing: Space.small) {
            Field($word, say("찾을 말"), .search, focus: $typing) { finder.next() }
            Text(finder.hits.isEmpty ? "0" : "\(finder.index + 1)/\(finder.hits.count)").type(.sub).foregroundStyle(Tone.faint).frame(minWidth: 40)
            GlassButton(.back, say("앞의 것"), size: .small) { finder.previous() }
            GlassButton(.next, say("다음 것"), size: .small) { finder.next() }
        }
        .frame(maxWidth: Extent.reading)
        .padding(.horizontal, Space.side)
        .padding(.vertical, 6)
        .onChange(of: word) { if let writing { finder.look(for: word, in: writing) } }
        .onKeyPress(.escape) {
            self.finder = nil
            return .handled
        }
    }

    private static func read(_ text: String, _ name: String) async -> Writing {
        switch FileKind(name) {
        case .prose: await Writing.read(text)
        default:
            text.isEmpty ? Writing() : Writing(blocks: [Block(id: 0, .code(Block.Code(language: name.split(separator: ".").last.map(String.init), text: text)))])
        }
    }
}
