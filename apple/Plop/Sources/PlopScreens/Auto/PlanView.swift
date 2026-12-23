import PlopData
import PlopDesign
import PlopStore
import SwiftUI

/// 부탁한 기능의 계획. 무엇을 언제 어떻게 할지 보고, 말로 고치고, 붙인다.
public struct PlanView: View {
    private let id: String
    @Environment(Plop.self) private var plop
    /// 다르게 말할 때마다 하나씩 는다. 그때마다 계획이 설 때까지 다시 기다린다.
    @State private var turn = 0

    public init(_ id: String) { self.id = id }

    public var body: some View {
        Leaf(say("새 기능"), width: Extent.reading) {
            Loaded(plop.auto.plan(id)) { plan in PlanPage(plan: plan) { turn += 1 } }
        }
        .task(id: turn) { await plop.auto.wait(plan: id) }
    }
}

private struct PlanPage: View {
    let plan: AddonPlan
    let revised: () -> Void
    @Environment(Plop.self) private var plop
    @Environment(\.go) private var go
    @State private var text = ""
    @State private var isTyping = false
    @State private var isBusy = false

    var body: some View {
        Column(width: Extent.reading, gap: Space.group) {
            if let asked = plan.asked { Text(asked).type(.row).foregroundStyle(Tone.muted).padding(.top, Space.small) }
            if plan.isThinking {
                HStack(spacing: Space.medium) {
                    PlopDesign.Mark.running
                    Text(say("계획을 짜는 중")).type(.row).foregroundStyle(Tone.text)
                }
                .accessibilityElement(children: .combine)
            } else {
                if let error = plan.error { Hint(error, .report) }
                if plan.name != nil { PlanCard(plan: plan) }
                if plan.isOver { over } else if !plan.acts.isEmpty { ActRow(items: acts).disabled(isBusy) }
            }
            if !plan.isOver, !plan.isThinking { talk }
        }
    }

    // MARK: 단추

    private var acts: [ActRow.Item] {
        plan.acts.enumerated().map { i, act in
            .init(id: act.id, label: act.label, role: act.id == "drop" ? .side : i == 0 ? .main : .near) { press(act) }
        }
    }

    private func press(_ act: Need.Act) {
        isBusy = true
        Task {
            if let answer = await plop.press(plan: plan.id, act) {
                if let addon = answer.addon { go(.addon(addon)) } else if act.id == "drop" { go(.auto(.addons)) }
            }
            isBusy = false
        }
    }

    @ViewBuilder private var over: some View {
        if let addon = plan.addon {
            GlassButton(say("붙인 기능 보기"), nil, .main) { go(.addon(addon)) }
        } else if let job = plan.job {
            GlassButton(say("만드는 일 보기"), nil, .main) { go(.job(job)) }
        } else {
            Hint(say("그만둔 계획이에요"))
        }
    }

    // MARK: 다르게 말하기

    private var talk: some View {
        VStack(alignment: .leading, spacing: Space.small) {
            SectionHead(say("다르게 하고 싶으면")).padding(.horizontal, Space.card)
            BookingWords(text: $text, isTyping: $isTyping, hint: say("아침 말고 저녁에 해 줘"))
            HStack {
                Spacer(minLength: 0)
                GlassButton(isBusy ? say("보내는 중") : say("다시 짜기"), size: .small, action: revise).disabled(said.isEmpty || isBusy)
            }
        }
    }

    private var said: String { text.trimmingCharacters(in: .whitespacesAndNewlines) }

    private func revise() {
        isBusy = true
        Task {
            if await plop.revise(plan: plan.id, said) != nil {
                text = ""
                revised()
            }
            isBusy = false
        }
    }
}

/// 짜 온 계획: 이름과 하는 일, 때, 받는 것과 내놓는 것, 권한.
private struct PlanCard: View {
    let plan: AddonPlan

    var body: some View {
        Card {
            VStack(alignment: .leading, spacing: Space.medium) {
                VStack(alignment: .leading, spacing: 4) {
                    if let name = plan.name { Text(name).type(.head).foregroundStyle(Tone.strong) }
                    if let about = plan.about { Text(about).type(.row).foregroundStyle(Tone.text) }
                }
                FactLine(say("언제"), plan.when)
                FactLine(say("읽는 것"), plan.input)
                FactLine(say("내놓는 것"), plan.output)
                FactLine(say("쓰는 권한"), plan.rights.isEmpty ? nil : plan.rights.joined(separator: ", "))
                FactLine(say("먼저 이을 것"), plan.needs.isEmpty ? nil : plan.needs.joined(separator: ", "))
                if let same = plan.same { Hint(say("하는 일이 같은 기능이 이미 있어요: \(same)"), .info) }
                if let why = plan.why { Text(why).type(.sub).foregroundStyle(Tone.muted) }
                if let check = plan.check { Hint(check, .info) }
                if let prompt = plan.prompt { Fold(say("AI 에게 시키는 말")) { Text(prompt).type(.sub).foregroundStyle(Tone.muted).textSelection(.enabled) } }
            }
        }
    }
}
