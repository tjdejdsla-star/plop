import PlopData
import PlopDesign
import PlopStore
import SwiftUI

/// 기능 붙이기. 말로 부탁하면 plop 이 짜 온 것을 보고, 다르게 말하고, 붙인다.
public struct PlanView: View {
    /// 아직 아무것도 부탁하지 않은 자리의 이름표.
    static let new = "new"

    @State private var id: String?
    @Environment(Plop.self) private var plop
    /// 다르게 말할 때마다 하나씩 는다. 그때마다 계획이 설 때까지 다시 기다린다.
    @State private var turn = 0

    public init(_ id: String) { _id = State(initialValue: id == Self.new ? nil : id) }

    public var body: some View {
        SettingPage(say("기능 붙이기")) {
            VStack(alignment: .leading, spacing: 0) {
                let plan = id.flatMap { plop.auto.plan($0).value }
                PlanAsk(plan: plan) { id = $0 }
                if let id {
                    Loaded(plop.auto.plan(id)) { PlanBody(plan: $0) { turn += 1 } } wait: { PlanWait() }.padding(.top, 22)
                }
            }
            .padding(.top, 18)
        }
        .environment(\.settingBack, say("내 기능"))
        .environment(\.isRising, true)
        .task(id: Wait(id: id, turn: turn)) { if let id { await plop.auto.wait(plan: id) } }
    }

    private struct Wait: Equatable {
        let id: String?
        let turn: Int
    }
}

/// 어떤 기능이 있으면 좋을지 적는 칸. 계획이 나온 뒤에는 무엇을 부탁했는지로 남는다.
private struct PlanAsk: View {
    let plan: AddonPlan?
    let asked: (String) -> Void
    @Environment(Plop.self) private var plop
    @State private var text = ""
    @State private var isTyping = false
    @State private var isAsking = false

    var body: some View {
        VStack(alignment: .leading, spacing: 0) {
            Text(say("어떤 기능이 있으면 좋을까요?")).type(.sub, .medium).foregroundStyle(Tone.faint).padding(.bottom, 8)
            BookingWords(text: $text, isTyping: $isTyping, hint: say("예: 평일 아침마다 가족이 보낸 메일만 골라 누가 무엇을 물었는지 알려 줘"), least: 57, isCard: true)
            if plan == nil || plan?.error != nil {
                GlassButton(isAsking ? say("보내는 중") : say("plop 에게 짜 달라기"), nil, .main, size: .mid, wide: true, action: ask)
                    .disabled(!canAsk)
                    // 못 누르는 동안은 같은 유리를 옅게 둔다
                    .environment(\.isBehind, !canAsk)
                    .opacity(canAsk ? 1 : 0.175)
                    .padding(.top, 14)
            }
        }
        .onChange(of: plan?.asked, initial: true) { if text.isEmpty, let asked = plan?.asked { text = asked } }
    }

    private var said: String { text.trimmingCharacters(in: .whitespacesAndNewlines) }
    private var canAsk: Bool { said.count > 4 && !isAsking }

    private func ask() {
        isAsking = true
        isTyping = false
        Task {
            if let plan = await plop.plan(addon: said) { asked(plan.id) }
            isAsking = false
        }
    }
}

private struct PlanWait: View {
    var body: some View {
        HStack(spacing: 10) {
            BusyDot().accessibilityHidden(true)
            Text(say("plop 이 짜는 중이에요")).type(.value).foregroundStyle(Tone.faint)
        }
        .accessibilityElement(children: .combine)
    }
}

/// 짜 온 것과, 붙이거나 다르게 말하는 자리.
private struct PlanBody: View {
    let plan: AddonPlan
    let revised: () -> Void
    @Environment(Plop.self) private var plop
    @Environment(\.go) private var go
    @Environment(\.leave) private var leave
    /// 지금 누른 단추.
    @State private var pressing: String?

    var body: some View {
        if plan.isThinking {
            PlanWait()
        } else {
            VStack(alignment: .leading, spacing: 0) {
                if let error = plan.error { Text(error).type(.value).foregroundStyle(Tone.muted).fixedSize(horizontal: false, vertical: true) }
                if let line = plan.line { Text(line).tracking(-0.3).lineSpacing(4).type(.body, .medium).foregroundStyle(Tone.strong).fixedSize(horizontal: false, vertical: true).padding(.bottom, pick(0, 4)) }
                facts
                notes.padding(.top, 12)
                if plan.isOver { over.padding(.top, 18) } else if !plan.acts.isEmpty { acts.padding(.top, 18) }
            }
        }
    }

    private var facts: some View {
        let all: [(name: String, text: String?)] = [
            (say("이름"), plan.name), (say("하는 일"), plan.about), (say("때"), plan.when), (say("받는 것"), plan.input), (say("내놓는 것"), plan.output),
            (say("쓰는 권한"), plan.rights.isEmpty ? nil : plan.rights.joined(separator: ", ")), (say("이미 있는 기능"), plan.same),
        ]
        return SettingGroup {
            ForEach(all.filter { $0.text != nil }, id: \.name) { fact in LongRow(fact.name, fact.text) { EmptyView() } }
        }
    }

    private var notes: some View {
        VStack(alignment: .leading, spacing: 8) {
            if !plan.needs.isEmpty {
                Button { go(.settings(.tools)) } label: {
                    HStack(spacing: 4) {
                        Text(say("돌리려면 \(plan.needs.joined(separator: ", "))이 필요해요")).type(.sub, .medium).foregroundStyle(Tone.muted)
                        Glyph(.next, 10, .semibold).foregroundStyle(Tone.trace)
                    }
                    .frame(minHeight: 32)
                    .contentShape(Rectangle())
                }
                .buttonStyle(DimStyle())
            }
            if let check = plan.check { Text(check).type(.sub).foregroundStyle(Tone.muted) }
            if let why = plan.why { Text(why).type(.sub).foregroundStyle(Tone.faint) }
            if let prompt = plan.prompt { PlanPrompt(text: prompt) }
        }
        .fixedSize(horizontal: false, vertical: true)
    }

    // MARK: 단추

    private var acts: some View {
        VStack(alignment: .leading, spacing: 18) {
            VStack(spacing: 10) {
                HStack(spacing: 10) {
                    ForEach(Array(plan.acts.filter { $0.id != "drop" }.enumerated().reversed()), id: \.element.id) { i, act in
                        GlassButton(pressing == act.id ? say("하는 중") : act.label, nil, i == 0 ? .main : .plain, size: .mid, wide: true) { press(act) }
                    }
                }
                if let drop = plan.acts.first(where: { $0.id == "drop" }) {
                    Button { press(drop) } label: {
                        Text(drop.label).type(.value, .medium).underline().foregroundStyle(Tone.faint).frame(minHeight: Extent.touch).contentShape(Rectangle())
                    }
                    .buttonStyle(DimStyle())
                }
            }
            .disabled(pressing != nil)
            SayLine(say("다르게 말하기"), say("다시 짜 달라기"), isPill: true) { words in
                guard await plop.revise(plan: plan.id, words) != nil else { return false }
                revised()
                return true
            }
        }
    }

    private func press(_ act: Need.Act) {
        pressing = act.id
        Task {
            if let answer = await plop.press(plan: plan.id, act) { close(answer.addon, act) }
            pressing = nil
        }
    }

    /// 아이폰은 목록으로 돌아가 새 줄을 잠깐 밝히고, 목록이 늘 곁에 있는 Mac 은 붙인 것을 연다.
    private func close(_ addon: String?, _ act: Need.Act) {
        guard addon != nil || act.id == "drop" else { return }
        if !isMac, let leave {
            plop.auto.arrived = addon
            leave()
        } else {
            go(addon.map { .addon($0) } ?? .auto(.addons))
        }
    }

    @ViewBuilder private var over: some View {
        if let addon = plan.addon {
            GlassButton(say("붙인 기능 보기"), nil, .main, size: .big, wide: true) { go(.addon(addon)) }
        } else if let job = plan.job {
            GlassButton(say("만드는 일 보기"), nil, .main, size: .big, wide: true) { go(.job(job)) }
        } else {
            Hint(say("그만둔 계획이에요"))
        }
    }
}

/// 때마다 AI 가 받을 지시. 접어 둔다.
private struct PlanPrompt: View {
    let text: String
    @State private var isOpen = false

    var body: some View {
        VStack(alignment: .leading, spacing: 8) {
            Button { withAnimation(Move.small) { isOpen.toggle() } } label: {
                HStack(spacing: 4) {
                    Text(isOpen ? say("plop 이 쓸 지시 접기") : say("plop 이 쓸 지시 보기")).type(.sub, .medium).foregroundStyle(Tone.muted)
                    Glyph(.down, 10, .semibold).foregroundStyle(Tone.trace).rotationEffect(.degrees(isOpen ? 180 : 0))
                }
                .frame(minHeight: 32)
                .contentShape(Rectangle())
            }
            .buttonStyle(.plain)
            .feel(isOpen)
            if isOpen {
                Text(text).type(.value).foregroundStyle(Tone.muted).textSelection(.enabled)
                    .frame(maxWidth: .infinity, alignment: .leading)
                    .padding(14)
                    .background(Tone.well, in: RoundedRectangle(cornerRadius: 12, style: .continuous))
                    .transition(.opacity)
            }
        }
    }
}
