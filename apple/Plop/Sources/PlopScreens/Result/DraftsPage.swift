import PlopData
import PlopDesign
import PlopStore
import SwiftUI

/// 시안 여럿을 넘겨 보며 하나를 고르는 화면. 고르면 plop 이 그것으로 마무리한다.
struct DraftsPage: View {
    let job: Int
    let title: String
    let drafts: Outcome.Drafts
    @State private var isAsking = false
    @Environment(Plop.self) private var plop
    @Environment(\.go) private var go

    var body: some View {
        let desk = plop.work.drafting(job)
        let now = drafts.item(desk.spot)
        Leaf(title, .own, width: Extent.reading) {
            Column(width: Extent.reading) {
                VStack(alignment: .leading, spacing: 16) {
                    head
                    DraftTabs(items: drafts.items, now: now?.id) { desk.spot = $0 }
                    DraftPages(items: drafts.items, desk: desk, isLive: false, opened: open)
                        .frame(height: 400)
                        .clipShape(shape)
                        .overlay { shape.strokeBorder(Tone.line, lineWidth: 0.5).allowsHitTesting(false) }
                        .overlay(alignment: .bottomTrailing) { widen }
                    if let now { about(now) }
                }
                .padding(.top, 4)
                .padding(.bottom, 20)
            }
            .bottomBar { foot(desk, now) }
        }
    }

    private var shape: RoundedRectangle { RoundedRectangle(cornerRadius: 18, style: .continuous) }

    private var head: some View {
        VStack(alignment: .leading, spacing: 6) {
            Text(kicker).type(12.5, .medium).foregroundStyle(Tone.faint).lineLimit(1)
            Text(title).tracking(-0.7).type(22, .semibold).foregroundStyle(Tone.strong).fixedSize(horizontal: false, vertical: true)
                .textSelection(.enabled).accessibilityAddTraits(.isHeader)
        }
        .frame(maxWidth: .infinity, alignment: .leading)
    }

    private var kicker: String {
        [say("시안 고르기"), say("\(drafts.items.count)개"), drafts.round > 1 ? say("다시 만든 \(drafts.round)번째") : nil].compactMap(\.self).joined(separator: " · ")
    }

    private var widen: some View {
        Text(say("크게 보기")).type(12, .semibold).foregroundStyle(.white)
            .padding(.horizontal, 12)
            .frame(height: 30)
            .background(.black.opacity(0.62), in: Capsule())
            .padding(10)
            .allowsHitTesting(false)
            .accessibilityHidden(true)
    }

    private func about(_ item: Outcome.Drafts.Item) -> some View {
        VStack(alignment: .leading, spacing: 4) {
            Text(item.title).tracking(-0.3).type(16, .semibold).foregroundStyle(Tone.strong)
            if let about = item.about { Text(about).type(14).foregroundStyle(Tone.faint).fixedSize(horizontal: false, vertical: true) }
        }
        .id(item.id)
        .transition(.opacity)
        .accessibilityElement(children: .combine)
    }

    private func open(_ item: Outcome.Drafts.Item) {
        #if os(iOS)
        go(.drafts(job))
        #else
        if let show = item.show { go(.show(show)) }
        #endif
    }

    // MARK: 아래

    private func foot(_ desk: Drafting, _ now: Outcome.Drafts.Item?) -> some View {
        @Bindable var desk = desk
        return VStack(spacing: 8) {
            TextField(text: $desk.note, prompt: Text(say("고른 안에 덧붙일 말 (안 써도 돼요)")).foregroundStyle(Tone.hint), axis: .vertical) { Text(say("고른 안에 덧붙일 말")) }
                .textFieldStyle(.plain)
                .type(16)
                .lineLimit(1...3)
                .padding(.horizontal, 18)
                .padding(.vertical, 12)
                .glass(RoundedRectangle(cornerRadius: 23, style: .continuous), interactive: true)
            ZStack {
                HStack(spacing: 8) {
                    DraftButton(say("다시 만들기")) { isAsking = true }
                    DraftButton(say("\(now?.id ?? "")안으로 이어서"), isMain: true, isWide: true) { if let now { plop.choose(draft: now.id, of: job) } }
                }
                .disabled(desk.isSending || now == nil)
                .opacity(isAsking ? 0 : 1)
                .allowsHitTesting(!isAsking)
                .accessibilityHidden(isAsking)
                question
                    .opacity(isAsking ? 1 : 0)
                    .offset(y: isAsking ? 0 : 6)
                    .allowsHitTesting(isAsking)
                    .accessibilityHidden(!isAsking)
            }
            .animation(Move.small, value: isAsking)
        }
        .frame(maxWidth: Extent.reading)
        .padding(.horizontal, 14)
        .padding(.top, 6)
        .padding(.bottom, 10)
        // 답이 없으면 저절로 되돌아간다. 화면을 읽어 주는 동안에는 닫지 않는다
        .task(id: isAsking) {
            guard isAsking, !isRead else { return }
            try? await Task.sleep(for: .seconds(6))
            if !Task.isCancelled { isAsking = false }
        }
    }

    @Environment(\.accessibilityVoiceOverEnabled) private var isRead

    private var question: some View {
        HStack(spacing: 8) {
            VStack(alignment: .leading, spacing: 2) {
                Text(say("시안을 모두 새로 만들까요?")).tracking(-0.3).type(14.5, .semibold).foregroundStyle(Tone.strong)
                Text(say("지금 시안과 다른 방향으로 다시 만들어요.")).type(12).foregroundStyle(Tone.faint)
            }
            .lineLimit(2)
            .minimumScaleFactor(0.85)
            .frame(maxWidth: .infinity, alignment: .leading)
            .accessibilityElement(children: .combine)
            DraftButton(say("아니요"), isBig: false) { isAsking = false }
            DraftButton(say("새로 만들기"), isMain: true, isBig: false) {
                isAsking = false
                plop.choose(draft: nil, of: job)
            }
        }
    }
}

/// 시안을 화면 가득 한 장씩. 옆으로 밀거나 아래 단추로 바꾸고 그 자리에서 고른다.
struct DraftsWide: View {
    let job: Int
    @Environment(Plop.self) private var plop
    @Environment(\.leave) private var leave

    var body: some View {
        let drafts = plop.work.outcome(of: job)?.drafts, desk = plop.work.drafting(job)
        let now = drafts?.item(desk.spot)
        Leaf(now?.title ?? say("시안"), .view(isShown: true), width: .infinity) {
            DraftPages(items: drafts?.items ?? [], desk: desk, isLive: true) { _ in }
                .background(.white)
                .bottomBar { if let drafts { foot(drafts, desk, now) } }
        }
        .onChange(of: desk.done) { leave?() }
    }

    private func foot(_ drafts: Outcome.Drafts, _ desk: Drafting, _ now: Outcome.Drafts.Item?) -> some View {
        HStack(spacing: 6) {
            ForEach(drafts.items) { item in
                let isOn = item.id == now?.id
                Button { withAnimation(Move.small) { desk.spot = item.id } } label: {
                    Text(item.label).type(14, .semibold).foregroundStyle(isOn ? Tone.inverse : Tone.strong)
                        .padding(.horizontal, 14)
                        .frame(height: 40)
                        .background(isOn ? Tone.strong : Tone.fill, in: Capsule())
                }
                .buttonStyle(DimStyle())
                .accessibilityAddTraits(isOn ? .isSelected : [])
            }
            Spacer(minLength: 8)
            if drafts.isOpen, let now {
                DraftButton(say("\(now.id)안으로 이어서"), isMain: true) { plop.choose(draft: now.id, of: job) }.disabled(desk.isSending)
            }
        }
        .padding(.horizontal, 12)
        .padding(.top, 10)
        .padding(.bottom, 8)
        .background { Tone.page.ignoresSafeArea() }
        .overlay(alignment: .top) { Tone.line.frame(height: 0.5) }
        .feel(desk.spot)
    }
}

/// 이미 고른 시안이거나, 고른 안으로 마무리한 결과일 때의 한 줄.
struct DraftsNote: View {
    let outcome: Outcome?

    var body: some View {
        if let words { Text(words).type(13.5, .medium).foregroundStyle(Tone.faint).fixedSize(horizontal: false, vertical: true) }
    }

    private var words: String? {
        if let drafts = outcome?.drafts {
            if let key = drafts.picked {
                let name = drafts.items.first { $0.id == key }?.named ?? ""
                return say("고른 시안: \(key)안\(name) · \(drafts.items.count)개 가운데")
            }
            if drafts.isRemade { return say("시안을 새로 만들고 있어요") }
        }
        return outcome?.chosen.map { say("고른 시안 \($0.id)안\($0.name.map { " 「\($0)」" } ?? "")으로 마무리한 결과예요.") }
    }
}
