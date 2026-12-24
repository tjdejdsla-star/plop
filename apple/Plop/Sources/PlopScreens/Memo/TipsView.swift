import PlopData
import PlopDesign
import PlopStore
import SwiftUI

/// plop 이 찾아 온 것. 하는 일에 맞춰 날마다 몇 가지를 골라 온다. 메모 화면의 한 칸이다.
struct TipList: View {
    /// 찾는 말. 비어 있으면 모두.
    var word = ""
    @Environment(Plop.self) private var plop
    @Environment(\.accessibilityReduceMotion) private var isCalm

    /// 담거나 넘긴 카드는 조금 오므라들며 사라진다.
    private static let leaving = AnyTransition.asymmetric(insertion: .opacity, removal: .opacity.combined(with: .scale(scale: 0.96, anchor: .top)))

    var body: some View {
        Loaded(plop.memos.tips) { page in
            let fresh = sifted(page.fresh), kept = sifted(page.kept), hidden = sifted(page.hidden)
            roll {
                head(page).padding(.top, pick(0, Space.tight))
                if fresh.isEmpty {
                    Text(none(page)).type(.value).foregroundStyle(Tone.faint).padding(.top, 28)
                } else {
                    VStack(spacing: Space.medium) { ForEach(fresh) { TipCard(tip: $0).transition(Self.leaving) } }.padding(.top, Space.large)
                }
                if Novel.tips.isIn, !kept.isEmpty {
                    TipFold(title: say("담은 것 \(kept.count)")) { VStack(spacing: Space.medium) { ForEach(kept) { TipCard(tip: $0, isKept: true) } }.padding(.top, Space.small) }
                }
                if !hidden.isEmpty {
                    TipFold(title: say("관심 없음으로 넘긴 것 \(hidden.count)")) { ForEach(hidden) { HiddenTip(tip: $0) } }
                }
            }
            .animation(isCalm ? nil : .timingCurve(0.2, 0.8, 0.2, 1, duration: 0.42), value: fresh.map(\.id))
            .refreshable { await plop.memos.tips.reload() }
        } wait: {
            LinesWait()
        }
    }

    @ViewBuilder private func roll(@ViewBuilder _ inside: () -> some View) -> some View {
        if isMac {
            Column(content: inside)
        } else {
            MemoRoll { VStack(alignment: .leading, spacing: 0, content: inside).padding(.horizontal, Space.medium).padding(.top, Space.medium) }
        }
    }

    private func sifted(_ tips: [Tip]) -> [Tip] {
        guard let sift = Sift(word) else { return tips }
        return tips.filter { sift.finds(Sift.Hay($0.title, $0.why, $0.step, $0.source)) }
    }

    private func head(_ page: TipPage) -> some View {
        HStack(alignment: .top, spacing: Space.medium) {
            Text(page.morning.map { say("plop 이 매일 아침 \($0) 에 찾아 와요. 담으면 메모가 되고, 관심 없음으로 넘기면 비슷한 건 덜 찾아와요.") }
                ?? say("plop 이 날마다 찾아 와요. 담으면 메모가 되고, 관심 없음으로 넘기면 비슷한 건 덜 찾아와요."))
                .type(.sub).foregroundStyle(Tone.faint).fixedSize(horizontal: false, vertical: true)
                .frame(maxWidth: .infinity, alignment: .leading)
            GlassButton(page.isBusy ? say("찾는 중") : say("지금 찾기"), size: .chip) { plop.findTips() }.fontWeight(.semibold).disabled(page.isBusy)
        }
    }

    private func none(_ page: TipPage) -> String {
        if !word.isEmpty { return say("‘\(word)’에 맞는 것이 없어요") }
        if page.isBusy { return say("찾고 있어요. 다 찾으면 여기에 둘게요.") }
        return page.morning == nil ? say("새로 찾아 온 것이 없어요. 다시 찾아볼게요.") : say("새로 찾아 온 것이 없어요. 아침에 다시 찾아볼게요.")
    }
}

/// 드물게 보는 것을 접어 두는 줄.
private struct TipFold<Inside: View>: View {
    let title: String
    @ViewBuilder let inside: Inside
    @State private var isOpen = false

    var body: some View {
        Button { withAnimation(Move.fold(opens: !isOpen)) { isOpen.toggle() } } label: {
            HStack(spacing: 6) {
                Text(title).type(.sub, .medium).foregroundStyle(Tone.faint)
                Glyph(.next, 11, .semibold).foregroundStyle(Tone.trace).rotationEffect(.degrees(isOpen ? 90 : 0))
                Spacer(minLength: 0)
            }
            .padding(.top, Space.wide).padding(.bottom, 6)
            .contentShape(Rectangle())
        }
        .buttonStyle(DimStyle())
        .feel(isOpen)
        .accessibilityValue(isOpen ? say("펼침") : say("접힘"))
        if isOpen { inside.transition(.opacity) }
    }
}

private struct HiddenTip: View {
    let tip: Tip
    @Environment(Plop.self) private var plop

    var body: some View {
        HStack(alignment: .firstTextBaseline, spacing: Space.medium) {
            Text(tip.title).type(.value).foregroundStyle(Tone.muted).lineLimit(2).frame(maxWidth: .infinity, alignment: .leading)
            Button(say("되돌리기")) { plop.unhide(tip: tip) }.buttonStyle(DimStyle()).type(.sub, .semibold).foregroundStyle(Tone.strong)
        }
        .padding(.vertical, 9)
    }
}

/// 찾아 온 것 하나. 누르면 원본, 까닭과 해 본다면 할 것까지 적혀 있다.
private struct TipCard: View {
    let tip: Tip
    var isKept = false
    @Environment(Plop.self) private var plop
    @Environment(\.openURL) private var open
    @Environment(\.go) private var go

    var body: some View {
        VStack(alignment: .leading, spacing: 0) {
            Button(action: read) {
                VStack(alignment: .leading, spacing: 5) {
                    Text(from).type(.tag).foregroundStyle(Tone.trace).lineLimit(1)
                    Text(tip.title).type(.value, .bold).foregroundStyle(Tone.strong).lineLimit(3)
                    if let why = tip.why { Text(why).type(.sub).foregroundStyle(Tone.faint).lineLimit(2) }
                }
                .multilineTextAlignment(.leading)
                .frame(maxWidth: .infinity, alignment: .leading)
                .contentShape(Rectangle())
            }
            .buttonStyle(DimStyle())
            .accessibilityHint(say("원본 열기"))
            if let step = tip.step { trial(step).padding(.top, Space.medium) }
            Pills {
                GlassButton(say("관심 없음"), size: .answer) { plop.hide(tip: tip) }
                if !isKept { GlassButton(say("담기"), nil, .main, size: .answer) { plop.keep(tip: tip) } }
            }
            .padding(.top, 14)
        }
        .padding(EdgeInsets(top: 16, leading: 18, bottom: 14, trailing: 18))
        .floats()
        .heldMenu { acts }
    }

    /// 꾹 누르면 바로 시켜 볼 수 있다.
    private var acts: [[MenuItem]] {
        [(tip.step != nil && tip.applied == nil ? [MenuItem(say("해 보기"), .sparks) { plop.apply(tip: tip.id) }] : []) + [MenuItem(say("원본 열기"), .link, action: read)]]
    }

    /// 해 본다면 무엇부터. 시켜 보았으면 그 일로 가는 단추가 있다.
    private func trial(_ step: String) -> some View {
        HStack(spacing: Space.small) {
            VStack(alignment: .leading, spacing: 4) {
                Text(say("해 본다면")).type(.tag, .semibold).foregroundStyle(Tone.faint)
                Text(step).type(.value).foregroundStyle(Tone.muted).fixedSize(horizontal: false, vertical: true)
            }
            .frame(maxWidth: .infinity, alignment: .leading)
            if let job = tip.applied?.jobs.first {
                GlassButton(say("보기"), size: .small) { go(.job(job)) }
            }
        }
        .padding(.horizontal, Space.medium).padding(.vertical, 10)
        .background(Tone.fill.opacity(0.6), in: RoundedRectangle(cornerRadius: 12, style: .continuous))
    }

    private var from: String { [tip.kind, tip.source].compactMap(\.self).joined(separator: " · ") }

    private func read() {
        plop.press(tip: tip.id, .open)
        if let url = tip.url { Inside.open(url, or: open) }
    }
}
