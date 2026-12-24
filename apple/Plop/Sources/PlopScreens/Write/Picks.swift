import PlopData
import PlopDesign
import PlopStore
import SwiftUI

/// 쓰는 동안 뜨는 고르기: `@` 로 가리키기, `/` 로 자주 쓰는 말.
@Observable final class Picks {
    private(set) var hits: [Hit] = []
    private(set) var over = 0
    /// 지금 적고 있는 `@낱말` 이나 `/낱말`.
    @ObservationIgnored private(set) var word: Substring = ""
    /// esc 로 닫은 낱말. 새 낱말을 시작할 때까지 다시 띄우지 않는다.
    @ObservationIgnored private var isShut = false
    @ObservationIgnored private var task: Task<Void, Never>?

    func look(at text: String, plop: Plop, project: String?) {
        guard let new = Self.word(in: text) else { return close() }
        if word.isEmpty || !new.hasPrefix(word.prefix(1)) { isShut = false }
        word = new
        guard !isShut else { return }
        task?.cancel()
        task = Task {
            try? await Task.sleep(for: .milliseconds(110))
            guard !Task.isCancelled else { return }
            let said = String(new.dropFirst())
            let found = new.hasPrefix("/") ? await plop.phrases(said, project: project) : await plop.mentions(said)
            // 그사이 더 쳤으면 옛 답이다
            guard !Task.isCancelled else { return }
            hits = Array(found.prefix(6))
            over = 0
        }
    }

    func close() {
        task?.cancel()
        word = ""
        isShut = false
        if !hits.isEmpty { hits = [] }
    }

    /// 고르는 글쇠면 처리하고 참.
    func key(_ key: EditorKey, choose: (Hit) -> Void) -> Bool {
        guard !hits.isEmpty else { return false }
        switch key {
        case .up: over = (over + hits.count - 1) % hits.count
        case .down: over = (over + 1) % hits.count
        case .enter, .tab: choose(hits[min(over, hits.count - 1)])
        case .escape:
            isShut = true
            task?.cancel()
            hits = []
        }
        return true
    }

    func point(at index: Int) { over = index }

    /// 맨 앞의 `/…` 또는 끝에 적고 있는 `@…`.
    static func word(in text: String) -> Substring? {
        if text.hasPrefix("/"), text.count <= 40, !text.contains(where: \.isNewline) { return text[...] }
        let last = text.suffix(31).split(whereSeparator: \.isWhitespace).last
        guard let last, last.hasPrefix("@"), text.last?.isWhitespace == false, last.count <= 30 else { return nil }
        return text[text.index(text.endIndex, offsetBy: -last.count)...]
    }
}

/// 쓰는 칸 바로 위에, 그 칸과 같은 너비로 뜨는 목록.
struct PickList: View {
    let picks: Picks
    /// 쓰는 칸의 가장 넓은 너비.
    let most: CGFloat
    let choose: (Hit) -> Void
    /// 글이 쓰는 칸의 글과 나란히 시작하는 자리.
    private static let lead: CGFloat = 14

    var body: some View {
        ZStack(alignment: .bottom) {
            if let first = picks.hits.first { list(first.isPhrase ? say("불러 쓰기") : say("가리키기")) }
        }
        .frame(maxWidth: most)
        .padding(.horizontal, Extent.barSide)
        .animation(.easeOut(duration: picks.hits.isEmpty ? 0.12 : 0.15), value: picks.hits)
    }

    private func list(_ title: String) -> some View {
        let shape = RoundedRectangle(cornerRadius: 16, style: .continuous)
        return ScrollView {
            VStack(alignment: .leading, spacing: 0) {
                Text(title).type(12).foregroundStyle(Tone.faint)
                    .padding(EdgeInsets(top: 8, leading: Self.lead, bottom: 4, trailing: 10))
                    .accessibilityAddTraits(.isHeader)
                ForEach(Array(picks.hits.enumerated()), id: \.element.id) { index, hit in row(hit, isOver: index == picks.over).onHover { if $0 { picks.point(at: index) } } }
            }
            .padding(4)
        }
        // 작은 화면에서 자리가 모자랄 때만 구른다
        .scrollBounceBehavior(.basedOnSize)
        .scrollDismissesKeyboard(.never)
        .background { shape.fill(Tone.card).shadow(color: .black.opacity(0.06), radius: 12, y: 4) }
        .overlay { shape.strokeBorder(pick(Tone.rule, Tone.line), lineWidth: 1).allowsHitTesting(false) }
        .transition(.opacity.combined(with: .offset(y: 6)))
    }

    private func row(_ hit: Hit, isOver: Bool) -> some View {
        Button { choose(hit) } label: {
            HStack(spacing: 8) {
                VStack(alignment: .leading, spacing: 2) {
                    Text(hit.title).type(pick(14, 16)).foregroundStyle(Tone.text)
                    if let line = hit.line { Text(line).type(12).foregroundStyle(Tone.faint) }
                }
                Spacer(minLength: 8)
                Text(hit.tag).type(12).foregroundStyle(Tone.trace).fixedSize()
            }
            .lineLimit(1)
            .padding(.leading, Self.lead)
            .padding(.trailing, 10)
            .frame(minHeight: hit.line == nil ? 40 : 56)
            .background(isOver ? Tone.well : .clear, in: RoundedRectangle(cornerRadius: 10, style: .continuous))
            .contentShape(Rectangle())
        }
        .buttonStyle(.plain)
        .accessibilityAddTraits(isOver ? .isSelected : [])
    }
}

private extension Hit {
    var isPhrase: Bool { kind == .snippet || kind == .start }

    /// 오른쪽 끝에 적는, 무엇인지.
    var tag: String {
        switch kind {
        case .project: sayOne("프로젝트")
        case .thread: say("스레드")
        case .memo: say("메모")
        case .file: say("파일")
        case .snippet: say("자주 쓰는 부탁")
        case .start: say("기본 부탁")
        }
    }
}
