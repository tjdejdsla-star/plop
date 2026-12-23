import PlopData
import PlopDesign
import PlopStore
import SwiftUI
import UniformTypeIdentifiers

/// 도구나 스킬을 더하는 자리. 받아서 살펴보기까지 하고, 붙일지는 `ToolDraftCard` 가 묻는다.
struct ToolAdder: View {
    let got: (ToolDraft) -> Void
    @State private var problem: String?
    @State private var isBusy = false
    @State private var isPicking = false
    @Environment(Plop.self) private var plop

    var body: some View {
        SettingGroup(say("도구 더하기"), hint: say("GitHub 주소나, 만든 곳에서 알려 준 설정 글을 그대로 붙여 넣어도 돼요")) {
            VStack(alignment: .leading, spacing: 0) {
                AddLine(say("주소나 설정 글"), trying: { text in await add(text.hasPrefix("https://") ? .link(text) : .text(text)) })
                if isBusy { waiting }
                if let problem { Hint(problem, .info).padding(.horizontal, Space.card).padding(.bottom, Space.medium) }
            }
            #if os(macOS)
            Row(say("이 컴퓨터의 폴더나 파일에서"), .folder, action: { isPicking = true })
                .fileImporter(isPresented: $isPicking, allowedContentTypes: [.folder, .zip, .text, .json]) { result in
                    if case .success(let file) = result { Task { _ = await add(.file(file.path(percentEncoded: false))) } }
                }
            #endif
        }
        .here("tools.add")
    }

    private var waiting: some View {
        HStack(spacing: Space.small) {
            PlopDesign.Mark.running
            Text(say("받고 있어요")).type(.sub).foregroundStyle(Tone.faint)
        }
        .padding(.horizontal, Space.card)
        .padding(.bottom, Space.medium)
    }

    private func add(_ source: API.ToolSource) async -> Bool {
        (isBusy, problem) = (true, nil)
        defer { isBusy = false }
        do throws(Fault) {
            got(try await plop.add(tool: source))
            return true
        } catch {
            problem = error.line
            return false
        }
    }
}

/// 받은 것: 무엇을 하고, 무엇이 위험하고, 무엇을 허용해야 하는지 보이고 붙일지 묻는다.
struct ToolDraftCard: View {
    @State private var draft: ToolDraft
    private let done: () -> Void
    @State private var isBusy = false
    @Environment(Plop.self) private var plop

    init(draft: ToolDraft, done: @escaping () -> Void) {
        _draft = State(initialValue: draft)
        self.done = done
    }

    var body: some View {
        Card {
            VStack(alignment: .leading, spacing: Space.medium) {
                HStack(spacing: Space.small) {
                    Text(draft.name).type(.row, .semibold).foregroundStyle(Tone.strong)
                    if let kind = draft.kind { Text(kind).type(.sub).foregroundStyle(Tone.faint) }
                    Spacer(minLength: 0)
                    if draft.isReading { PlopDesign.Mark.running }
                }
                if draft.isReading { Hint(say("무엇을 하는 도구인지 살펴보고 있어요")) }
                VStack(alignment: .leading, spacing: Space.small) {
                    FactLine(say("하는 일"), draft.does)
                    FactLine(say("위험"), draft.risk)
                    FactLine(say("필요한 권한"), draft.needs)
                }
                HStack(spacing: Space.small) {
                    Spacer(minLength: 0)
                    GlassButton(say("버리기"), size: .small) { settle(false) }
                    GlassButton(draft.isUpdate ? say("새 판으로 바꾸기") : say("붙이기"), nil, .main, size: .small) { settle(true) }.disabled(draft.isReading)
                }
                .disabled(isBusy)
            }
        }
        .task {
            // 다 살펴봤다는 소식은 내 차례의 카드로 온다. 여기서는 그 카드를 기다리지 않고 바로 보인다
            while draft.isReading, !Task.isCancelled {
                try? await Task.sleep(for: .seconds(2))
                if let new = await plop.draft(draft.id) { draft = new }
            }
        }
    }

    private func settle(_ attach: Bool) {
        isBusy = true
        Task {
            if await plop.settle(draft: draft, attach: attach) { done() }
            isBusy = false
        }
    }
}

/// 앞서 받아 두고 아직 정하지 않은 것. 내 차례에도 같은 물음이 있다.
struct WaitingDraft: View {
    let id: String
    @State private var draft: ToolDraft?
    @Environment(Plop.self) private var plop

    var body: some View {
        VStack(spacing: 0) {
            if let draft { ToolDraftCard(draft: draft) { self.draft = nil } }
        }
        .task { draft = await plop.draft(id) }
    }
}
