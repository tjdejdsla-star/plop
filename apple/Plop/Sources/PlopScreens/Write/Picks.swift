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

/// 쓰는 칸 바로 위에 뜨는 목록.
struct PickList: View {
    let picks: Picks
    let choose: (Hit) -> Void
    @Environment(\.barMost) private var most

    var body: some View {
        ZStack(alignment: .bottom) {
            if !picks.hits.isEmpty {
                VStack(spacing: 0) {
                    ForEach(Array(picks.hits.enumerated()), id: \.element.id) { index, hit in
                        Row(hit.title, sub: hit.line, chosen: index == picks.over) { choose(hit) } lead: {
                            RowIcon(hit.icon, chosen: index == picks.over)
                        } tail: { EmptyView() }
                        .onHover { if $0 { picks.point(at: index) } }
                    }
                }
                .denseRows()
                .padding(6)
                .frame(maxWidth: 420, alignment: .leading)
                .glass(RoundedRectangle(cornerRadius: Round.large, style: .continuous))
                .transition(.opacity)
            }
        }
        .frame(maxWidth: most, alignment: .leading)
        .padding(.horizontal, Extent.barSide)
        .animation(Move.small, value: picks.hits.isEmpty)
    }
}

private extension Hit {
    var icon: Icon {
        switch kind {
        case .project: .project
        case .thread: .work
        case .memo: .memo
        case .file: .file
        case .snippet: .talk
        case .start: .spark
        }
    }
}
