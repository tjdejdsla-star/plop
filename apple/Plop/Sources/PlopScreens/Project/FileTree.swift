import PlopData
import PlopDesign
import PlopStore
import SwiftUI

/// 폴더를 나무로. 누르면 그 자리에서 펴지고, 파일은 옆에 열린다. 찾으면 이름과 파일 안의 글을 함께 본다.
struct FileTree: View {
    private let root: String
    private let path: String
    @Environment(Plop.self) private var plop
    @State private var tree: Tree?

    init(root: String, open path: String = "") {
        self.root = root
        self.path = path
    }

    var body: some View {
        Group {
            if let tree { FileList(tree: tree) } else { SkeletonRows(6, tall: false) }
        }
        .task(id: root) {
            let new = plop.files.tree(root, open: path)
            tree = new
            await new.load()
        }
    }
}

private struct FileList: View {
    @Bindable var tree: Tree
    /// 이름을 바꾸는 중인 줄.
    @State private var renaming: String?

    var body: some View {
        if let fault = tree.fault {
            Blank(fault.line, .retry) { GlassButton(say("다시 해 보기"), .retry) { Task { await tree.load() } } }
        } else if tree.isLoading {
            SkeletonRows(6, tall: false)
        } else {
            Lines {
                Field($tree.word, say("이름이나 안의 글로 찾기"), .search).padding(.horizontal, Space.tight).padding(.bottom, Space.small)
                if tree.word.isEmpty { rows } else { found }
            }
            .denseRows()
            .refreshable { await tree.load() }
        }
    }

    @ViewBuilder private var rows: some View {
        ForEach(tree.rows) { FileRow(row: $0, tree: tree, renaming: $renaming) }
        if tree.rows.isEmpty { Blank(say("빈 폴더예요"), .folder) }
    }

    @ViewBuilder private var found: some View {
        if !tree.names.isEmpty {
            SectionHead(say("파일 이름"), count: tree.names.count).padding(.horizontal, Space.medium)
            ForEach(tree.names, id: \.self) { FoundFile(path: $0, sub: nil, root: tree.root) }
        }
        if !tree.spots.isEmpty {
            SectionHead(say("파일 안의 글"), count: tree.spots.count).padding(.horizontal, Space.medium).padding(.top, Space.small)
            ForEach(tree.spots) { FoundFile(path: $0.path, sub: $0.text, root: tree.root) }
        }
        if tree.names.isEmpty, tree.spots.isEmpty {
            if tree.isLooking { SkeletonRows(4) } else { Blank(say("“\(tree.word)”에 맞는 파일이 없어요"), .search) }
        }
    }
}

private struct FoundFile: View {
    let path: String
    let sub: String?
    let root: String
    @Environment(\.go) private var go
    @Environment(\.here) private var here

    var body: some View {
        let place = Place.page(path, in: root)
        Row(path.split(separator: "/").last.map(String.init) ?? path, FileKind(path).icon, sub: sub ?? folder, chosen: here == place, action: { go(place) })
    }

    /// 같은 이름이 여럿일 때 가리게.
    private var folder: String? {
        let parts = path.split(separator: "/").dropLast()
        return parts.isEmpty ? nil : parts.joined(separator: " › ")
    }
}

private struct FileRow: View {
    let row: Tree.Row
    let tree: Tree
    @Binding var renaming: String?
    @Environment(Plop.self) private var plop
    @Environment(\.go) private var go
    @Environment(\.here) private var here

    var body: some View {
        if renaming == row.path {
            RenameField(row.name) { renaming = nil } save: { plop.rename(row, to: $0, in: tree) }.padding(.leading, indent)
        } else {
            Row(row.name, chosen: here == .page(row.path, in: tree.root), action: press) { lead } tail: { tail }
                .accessibilityValue(row.isFolder ? (row.isOpen ? say("펼침") : say("접힘")) : "")
                .disabled(row.isLocked)
                .heldMenu { menu }
                .slides(.trailing) {
                    Button { plop.trash(row, in: tree) } label: { Label(say("지우기"), systemImage: "trash") }.tint(Color(white: 0.24))
                }
        }
    }

    private var indent: CGFloat { CGFloat(row.depth) * 18 }

    private var lead: some View {
        HStack(spacing: Space.tight) {
            Glyph(.next, 9, .semibold)
                .foregroundStyle(Tone.trace)
                .rotationEffect(.degrees(row.isOpen ? 90 : 0))
                .frame(width: 12)
                .opacity(row.isFolder ? 1 : 0)
            RowIcon(row.isFolder ? .folder : FileKind(row.name).icon)
        }
        .padding(.leading, indent)
        .animation(Move.small, value: row.isOpen)
        .accessibilityHidden(true)
    }

    @ViewBuilder private var tail: some View {
        if row.isLocked { Glyph(.key, 11).foregroundStyle(Tone.trace).accessibilityLabel(say("비밀 파일이라 열지 않아요")) }
        if tree.waiting.contains(row.path) { ProgressView().controlSize(.small) }
    }

    private func press() {
        if row.isFolder { withAnimation(Move.small) { tree.toggle(row) } } else { go(.page(row.path, in: tree.root)) }
    }

    private func send() {
        guard let show = API.show(of: row.path, in: tree.root, isFolder: row.isFolder) else { return }
        Task { await Sender.send(show, plop) }
    }

    private var menu: [[MenuItem]] {
        guard !row.isLocked else { return [] }
        return [
            [
                MenuItem(row.isFolder ? say("이 폴더로 맡기기") : say("이 파일로 맡기기"), .write) { plop.give(row.path, in: tree.root, go) },
                MenuItem(row.isFolder ? say("하나로 묶어 보내기") : say("다른 앱으로 보내기"), .share, action: send),
            ],
            [
                MenuItem(say("이름 바꾸기"), .rename) { renaming = row.path },
                MenuItem(say("지우기"), .trash) { plop.trash(row, in: tree) },
            ],
        ]
    }
}

extension Plop {
    /// 쓰는 칸에 그 파일을 적어 두고, 그 파일이 있는 데로 간다. 무엇을 할지는 이어서 적는다.
    func give(_ path: String, in root: String, _ go: Go) {
        let target: Target
        switch Root(root) {
        case .project(let name):
            target = .room(name)
            go(.room(name))
        case .thread(let id):
            target = .thread(id)
            go(.thread(id))
        case .site, .all:
            target = .home
            go(.home)
        }
        pens[target].put("\(path) ")
    }
}

/// 이름으로 본 파일의 종류.
enum FileKind {
    case prose, code, photo, media, web, sheet, other

    init(_ name: String) {
        let ending = name.split(separator: ".").last.map { $0.lowercased() } ?? ""
        self =
            switch ending {
            case "md", "markdown", "txt", "text", "rst": .prose
            case "png", "jpg", "jpeg", "gif", "webp", "heic", "svg", "bmp", "avif", "ico": .photo
            case "mp4", "mov", "m4v", "webm", "mp3", "m4a", "wav", "aac": .media
            case "html", "htm": .web
            case "csv", "tsv", "xlsx", "xls", "numbers": .sheet
            case "pdf", "zip", "docx", "pptx", "hwp", "key", "pages", "dmg", "ttf", "otf", "woff", "woff2": .other
            default: .code
            }
    }

    var icon: Icon {
        switch self {
        case .prose: .rich
        case .photo: .photo
        case .web: .web
        case .media: .wave
        case .sheet: .grid
        case .code: .text
        case .other: .file
        }
    }
}
