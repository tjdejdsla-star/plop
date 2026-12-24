#if os(macOS)
import PlopData
import PlopDesign
import PlopStore
import SwiftUI

/// 창 위에 뜨는 "새 프로젝트": 이름과 설명, 그리고 묶을 폴더나 저장소. 만든 이름을 알려 주고, 그만두면 nil.
public struct ProjectMaker: View {
    private let done: (String?) -> Void
    @Environment(Plop.self) private var plop
    @State private var name = ""
    @State private var about = ""
    @State private var ground = ProjectGround()
    @State private var isBusy = false
    @FocusState private var isTyping: Bool

    public init(done: @escaping (String?) -> Void) { self.done = done }

    public var body: some View {
        VStack(spacing: 0) {
            head
            ScrollView {
                VStack(alignment: .leading, spacing: 16) {
                    slot(say("이름")) { TextField(say("프로젝트 이름"), text: $name).focused($isTyping).onSubmit(make) }
                    slot(say("설명")) { TextField(say("선택 사항"), text: $about, axis: .vertical).lineLimit(4...8) }
                    if isTaken { Text(say("이미 사용 중인 프로젝트 이름")).type(14).foregroundStyle(Tone.muted) }
                    GroundFold(ground: $ground) { if name.isEmpty { name = $0 } }
                }
                .padding(.horizontal, 24)
                .padding(.vertical, 15)
            }
            .scrollBounceBehavior(.basedOnSize)
            .fixedSize(horizontal: false, vertical: true)
            foot
        }
        .disabled(isBusy)
        .onAppear { isTyping = true }
    }

    private var head: some View {
        HStack {
            Text(say("새 프로젝트")).type(17, .semibold).foregroundStyle(Tone.strong).accessibilityAddTraits(.isHeader)
            Spacer(minLength: Space.small)
            if isBusy { PlopDesign.Mark.running }
            DeskButton(.close, say("닫기"), size: 12) { done(nil) }
        }
        .padding(.horizontal, 20)
        .deskHead(57)
    }

    private func slot(_ title: String, @ViewBuilder field: () -> some View) -> some View {
        VStack(alignment: .leading, spacing: 9) {
            Text(title).type(13, .medium).foregroundStyle(Tone.muted)
            field().textFieldStyle(.plain).type(15).foregroundStyle(Tone.text).padding(13)
                .background(Tone.fill, in: RoundedRectangle(cornerRadius: 11, style: .continuous))
        }
    }

    private var foot: some View {
        HStack(spacing: 10) {
            if isBusy, ground.kind == .gitHub { Text(say("받아 오고 있어요. 큰 저장소는 몇 분 걸려요")).type(13).foregroundStyle(Tone.faint) }
            Spacer(minLength: 0)
            DeskPill(say("취소")) { done(nil) }
            DeskPill(say("만들기"), isMain: true, action: make).disabled(!isReady)
        }
        .padding(.vertical, 14)
        .padding(.horizontal, 20)
        .overlay(alignment: .top) { Tone.line.frame(height: 1) }
    }

    private var said: String { name.trimmingCharacters(in: .whitespacesAndNewlines) }
    private var isTaken: Bool { plop.projects.cards.value?.contains { $0.name == said } ?? false }
    private var isReady: Bool { !isBusy && !said.isEmpty && said.count <= 40 && !isTaken && ground.isReady }

    private func make() {
        guard isReady else { return }
        isBusy = true
        let words = about.trimmingCharacters(in: .whitespacesAndNewlines)
        Task {
            let isMade = await plop.start(project: said, about: words.isEmpty ? nil : words, on: ground.base)
            isBusy = false
            if isMade { done(said) }
        }
    }
}

/// 프로젝트에 묶을 곳.
private struct ProjectGround {
    enum Kind: Hashable { case none, folder, gitHub }

    var kind = Kind.none
    var folder: Nook?
    var address = ""

    var isReady: Bool {
        switch kind {
        case .none: true
        case .folder: folder != nil
        case .gitHub: !address.isEmpty
        }
    }

    var base: Plop.Ground {
        switch kind {
        case .none: .none
        case .folder: folder.map { .folder($0.path) } ?? .none
        case .gitHub: .gitHub(address.trimmingCharacters(in: .whitespacesAndNewlines))
        }
    }
}

/// 폴더나 저장소는 드물게 고르므로 접어 둔다. 나중에 방에서도 묶을 수 있다.
private struct GroundFold: View {
    @Binding var ground: ProjectGround
    let named: (String) -> Void

    var body: some View {
        DeskFold(say("폴더나 저장소에 묶기")) {
            VStack(alignment: .leading, spacing: 12) {
                Chooser($ground.kind, [Choice(.none, say("빈 프로젝트")), Choice(.folder, say("내 폴더")), Choice(.gitHub, say("GitHub"))], .track)
                switch ground.kind {
                case .none: EmptyView()
                case .folder:
                    if let folder = ground.folder {
                        Row(folder.name, .folder, sub: folder.place, action: nil) { GlassButton(say("바꾸기"), size: .small) { ground.folder = nil } }
                    } else {
                        FolderPicker(project: nil) { picked in
                            ground.folder = picked
                            named(picked.name)
                        }
                    }
                case .gitHub: Field($ground.address, say("저장소 주소나 사용자/저장소"), .link)
                }
            }
            .padding(.top, 8)
        }
    }
}
#endif
