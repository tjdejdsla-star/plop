#if os(macOS)
import PlopData
import PlopDesign
import PlopStore
import SwiftUI

/// Mac 의 살펴보기 칸에서 보는 작업 폴더. 한 층씩 그 자리에서 들어가고, 파일의 줄을 누르면 그 줄을 인용해 요청한다.
public struct FilesDesk: View {
    private let thread: Int
    @FocusState private var isTyping: Bool
    @Environment(Plop.self) private var plop
    @Environment(\.go) private var go
    @Environment(\.jot) private var jot

    public init(thread: Int) { self.thread = thread }

    private var root: String { "thread:\(thread)" }

    public var body: some View {
        let walk = plop.files.walk(in: root)
        VStack(spacing: 0) {
            head(walk)
            if walk.isSearching { field(walk) }
            inside(walk).frame(maxWidth: .infinity, maxHeight: .infinity, alignment: .topLeading)
        }
        .type(13)
        .foregroundStyle(Tone.text)
        .background(Tone.inset)
        .task { walk.start() }
    }

    // MARK: 머리

    private func head(_ walk: FileWalk) -> some View {
        HStack(spacing: 8) {
            if walk.path.isEmpty { Glyph(.project, 13) } else { DeskButton(.back, say("상위 폴더"), size: 12, side: 25) { walk.up() } }
            Text(walk.path.isEmpty ? say("프로젝트 폴더") : walk.path).lineLimit(1).truncationMode(.middle)
            Spacer(minLength: 0)
            if walk.page?.kind == "text", !walk.isLoading, !walk.isLost {
                DeskButton(.talk, say("수정 요청"), size: 13, side: 26) { jot(walk.path + "\n", about: thread) }
                DeskButton(.write, say("텍스트 편집"), size: 13, side: 26) { go(.edit(walk.path, in: root)) }
            }
            DeskButton(.search, say("파일 내용 검색"), chosen: walk.isSearching, size: 13, side: 26) {
                walk.search()
                isTyping = walk.isSearching
            }
        }
        .padding(.horizontal, 12)
        .deskHead(42)
        .background(Tone.side)
    }

    private func field(_ walk: FileWalk) -> some View {
        @Bindable var walk = walk
        return TextField(say("파일 내용 검색 후 Return"), text: $walk.word)
            .textFieldStyle(.plain)
            .focused($isTyping)
            .padding(11)
            .background(Tone.fill, in: RoundedRectangle(cornerRadius: 10))
            .padding(10)
            .onSubmit { walk.look() }
            // 칸이 놓인 뒤에야 글쇠를 받는다
            .onAppear { isTyping = true }
    }

    // MARK: 속

    @ViewBuilder private func inside(_ walk: FileWalk) -> some View {
        if walk.isLoading {
            PlopDesign.Mark.running.frame(maxWidth: .infinity, maxHeight: .infinity)
        } else if walk.isLost {
            DeskEmpty(say("파일 접근 불가 · 위치와 권한 확인"), .lostFolder, say("처음으로")) { walk.open() }
        } else if let found = walk.found {
            if found.lines.isEmpty { DeskEmpty(say("검색 결과 없음"), .search) } else { hits(found, walk) }
        } else {
            switch walk.place {
            case .folder(let folder): if folder.entries.isEmpty { DeskEmpty(say("빈 폴더"), .project) } else { list(folder, walk) }
            case .page(let page) where page.kind == "text":
                SourceLines(text: page.text, spot: walk.line) { number, words in
                    jot("\(page.path) · " + say("\(number)행") + "\n> \(words.prefix(230))\n", about: thread)
                }
                .id(page.path + (page.tag ?? ""))
            case .page(let page):
                DeskEmpty(say("텍스트 미리보기 불가"), .file, say("대화에 경로 넣기")) { jot(page.path + "\n", about: thread) }
            case nil: Color.clear
            }
        }
    }

    private func list(_ folder: Folder, _ walk: FileWalk) -> some View {
        ScrollView {
            LazyVStack(alignment: .leading, spacing: 2) {
                ForEach(folder.entries) { entry in
                    Button { walk.open(walk.path.isEmpty ? entry.name : "\(walk.path)/\(entry.name)", isFolder: entry.isFolder) } label: { EntryLine(entry: entry) }
                        .disabled(entry.isLocked)
                }
                if folder.more > 0 { Text(say("외 \(folder.more)개")).foregroundStyle(Tone.muted).padding(9) }
            }
            .buttonStyle(DeskStyle(ink: Tone.text))
            .padding(9)
        }
    }

    private func hits(_ found: Sightings, _ walk: FileWalk) -> some View {
        ScrollView {
            LazyVStack(alignment: .leading, spacing: 4) {
                ForEach(found.lines) { hit in
                    Button { walk.open(hit.path, isFolder: false, line: hit.line) } label: {
                        VStack(alignment: .leading, spacing: 5) {
                            Text("\(hit.path) · " + say("\(hit.line)행")).type(13, .medium)
                            Text(hit.text).foregroundStyle(Tone.muted).lineLimit(1)
                        }
                        .padding(10)
                        .frame(maxWidth: .infinity, alignment: .leading)
                    }
                }
                if found.isCut { Text(say("일부 결과만 표시")).foregroundStyle(Tone.faint) }
            }
            .buttonStyle(DeskStyle(ink: Tone.text))
            .padding(10)
        }
    }
}

private struct EntryLine: View {
    let entry: Folder.Entry

    var body: some View {
        HStack(spacing: 10) {
            Glyph(entry.isFolder ? .project : .file, 13).frame(width: 16)
            Text(entry.name).type(13.5).lineLimit(1).truncationMode(.middle)
            Spacer()
            if entry.isLocked {
                Text(say("보호됨"))
            } else if entry.isFolder {
                Glyph(.next, 10)
            } else {
                Text(Int64(entry.size), format: .byteCount(style: .file)).foregroundStyle(Tone.faint)
            }
        }
        .padding(.horizontal, 11)
        .frame(height: 36)
    }
}

/// 줄 번호가 있는 글. 줄을 누르면 그 줄로 말을 건다.
private struct SourceLines: View {
    let text: String
    /// 찾아서 온 줄. 0 이면 처음부터.
    let spot: Int
    let choose: (Int, Substring) -> Void
    @State private var lines: [Substring] = []

    var body: some View {
        ScrollViewReader { scroll in
            ScrollView([.horizontal, .vertical]) {
                LazyVStack(alignment: .leading, spacing: 0) {
                    ForEach(lines.indices, id: \.self) { place in
                        Button { choose(place + 1, lines[place]) } label: { line(place) }
                            .buttonStyle(DeskStyle(chosen: place + 1 == spot, radius: 3, ink: Tone.text))
                            .help(say("이 줄을 인용해 요청하기"))
                            .id(place + 1)
                    }
                }
                .font(.system(size: 12, design: .monospaced))
                .padding(.vertical, 10)
            }
            .task {
                lines = text.split(separator: "\n", omittingEmptySubsequences: false)
                guard spot > 0 else { return }
                await Task.yield()
                scroll.scrollTo(spot, anchor: .center)
            }
        }
    }

    private func line(_ place: Int) -> some View {
        HStack(alignment: .firstTextBaseline, spacing: 12) {
            Text(verbatim: "\(place + 1)").foregroundStyle(Tone.faint).frame(width: 38, alignment: .trailing)
            Text(verbatim: String(lines[place])).fixedSize().padding(.vertical, 3)
        }
        .padding(.horizontal, 10)
    }
}
#endif
