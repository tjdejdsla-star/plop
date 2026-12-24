import PlopData
import PlopDesign
import PlopStore
import SwiftUI

/// 새 프로젝트를 만드는 칸. 이름만 있으면 되고, 폴더나 GitHub 저장소는 나중에 방에서도 묶을 수 있다.
struct NewProject: View {
    private enum Ground: Hashable { case none, folder, gitHub }

    /// 첫 프로젝트면 무엇인지 한 줄 알려 준다.
    let isFirst: Bool
    /// 만든 이름. 그만두면 nil.
    let done: (String?) -> Void
    @Environment(Plop.self) private var plop
    @State private var name: String
    @State private var focus = true
    @State private var ground = Ground.none
    @State private var folder: Nook?
    @State private var address = ""
    @State private var busy = false

    /// name 은 찾다가 만들 때 적어 둔 이름.
    init(isFirst: Bool, name: String = "", done: @escaping (String?) -> Void) {
        self.isFirst = isFirst
        self.done = done
        _name = State(initialValue: name)
    }

    var body: some View {
        Card {
            VStack(alignment: .leading, spacing: Space.medium) {
                Text(say("새 프로젝트")).type(.head).foregroundStyle(Tone.strong)
                if isFirst { Hint(say("같은 일에 대한 스레드와 파일, 기억을 한곳에 모아요")) }
                Field($name, say("이름"), problem: isTaken ? say("같은 이름이 이미 있어요") : nil, focus: $focus) { if ground == .none { make() } }
                Chooser($ground, [Choice(.none, say("빈 프로젝트")), Choice(.folder, say("내 폴더")), Choice(.gitHub, say("GitHub"))], .track)
                more
                HStack(spacing: Space.small) {
                    if busy { Hint(ground == .gitHub ? say("받아 오고 있어요. 큰 저장소는 몇 분 걸려요") : say("만드는 중이에요")) }
                    Spacer(minLength: 0)
                    if !isFirst { GlassButton(say("취소")) { done(nil) } }
                    GlassButton(say("만들기"), nil, .main, action: make).disabled(!isReady)
                }
            }
        }
        .disabled(busy)
    }

    @ViewBuilder private var more: some View {
        switch ground {
        case .none: EmptyView()
        case .folder:
            if let folder {
                Row(folder.name, .folder, sub: folder.place, action: nil) { GlassButton(say("바꾸기"), size: .small) { self.folder = nil } }
            } else {
                FolderPicker(project: nil) { picked in
                    folder = picked
                    if name.isEmpty { name = picked.name }
                }
            }
        case .gitHub: Field($address, say("저장소 주소나 사용자/저장소"), .link, done: make)
        }
    }

    private var said: String { name.trimmingCharacters(in: .whitespacesAndNewlines) }
    private var isTaken: Bool { plop.projects.cards.value?.contains { $0.name == said } ?? false }
    private var isReady: Bool {
        guard !busy, !said.isEmpty, !isTaken else { return false }
        return switch ground {
        case .none: true
        case .folder: folder != nil
        case .gitHub: !address.isEmpty
        }
    }

    private func make() {
        guard isReady else { return }
        busy = true
        let base: Plop.Ground =
            switch ground {
            case .none: .none
            case .folder: folder.map { .folder($0.path) } ?? .none
            case .gitHub: .gitHub(address.trimmingCharacters(in: .whitespacesAndNewlines))
            }
        Task {
            let made = await plop.start(project: said, on: base)
            busy = false
            if made { done(said) }
        }
    }
}

/// 컴퓨터의 폴더 고르기. 요즘 쓴 폴더가 먼저 보이고, 이름을 치면 찾는다. 아이폰에서도 Mac 의 폴더를 고른다.
struct FolderPicker: View {
    let project: String?
    let pick: (Nook) -> Void
    @Environment(Plop.self) private var plop
    @State private var word = ""
    @State private var found: [Nook]?
    @State private var browsing = false

    var body: some View {
        VStack(alignment: .leading, spacing: Space.small) {
            HStack(spacing: Space.small) {
                Field($word, say("폴더 이름"), .search)
                #if os(macOS)
                GlassButton(say("직접 고르기"), .folder) { browsing = true }
                    .fileImporter(isPresented: $browsing, allowedContentTypes: [.folder]) { chosen($0) }
                #endif
            }
            if let found {
                ForEach(found.prefix(6)) { nook in Row(nook.name, .folder, sub: nook.place, action: { pick(nook) }) }
                if found.isEmpty { Hint(word.isEmpty ? say("폴더 이름을 적으면 찾아 드려요") : say("그런 폴더를 찾지 못했어요")) }
            } else {
                SkeletonRows(3)
            }
        }
        .task(id: word) {
            try? await Task.sleep(for: .milliseconds(word.isEmpty ? 0 : 200))
            guard !Task.isCancelled else { return }
            let new = await plop.projects.nooks(word, for: project)
            if !Task.isCancelled { found = new }
        }
    }

    #if os(macOS)
    private func chosen(_ result: Result<URL, any Error>) {
        guard let url = try? result.get() else { return }
        pick(Nook(url))
    }
    #endif
}
