import PlopData
import PlopDesign
import PlopStore
import SwiftUI

/// AI 마다의 모델과 점검으로 가는 목록.
struct EnginesPage: View {
    @Environment(Plop.self) private var plop
    @Environment(\.go) private var go

    var body: some View {
        SettingPage(say("모델과 점검")) {
            SettingLoaded(plop.settings.engines) { engines in
                SettingGroup(icons: true) {
                    ForEach(Family.all(engines, plop.settings.accounts.value?.ai ?? [])) { family in
                        Row(family.engine.name, sub: family.line, opens: true, action: { go(AIPage.place(of: family.id)) }) {
                            EngineDot(family.engine.ai.dot, side: 8).frame(width: PlopDesign.Mark.slot).accessibilityHidden(true)
                        } tail: { EmptyView() }
                    }
                }
            }
        }
        .task { await plop.settings.accounts.watch() }
    }
}

/// AI 하나: 지금 어떤지, 모델, 안 될 때 살펴보기.
struct EnginePage: View {
    let id: String
    @Environment(Plop.self) private var plop

    var body: some View {
        SettingPage(family?.engine.name ?? say("AI"), lead: family?.line) {
            SettingLoaded(plop.settings.engines) { engines in
                if let family = family(in: engines) {
                    if !family.engine.models.isEmpty { ModelGroup(engine: family.engine) }
                    if family.engine.link != .missing { Checkup(engine: family.engine) }
                } else {
                    Blank(say("이 AI 는 목록에 없어요"), .spark)
                }
            }
        }
        .task { await plop.settings.accounts.watch() }
    }

    private var family: Family? { plop.settings.engines.value.flatMap(family) }
    private func family(in engines: Engines) -> Family? { Family.all(engines, plop.settings.accounts.value?.ai ?? []).first { $0.id == id } }
}

// MARK: - 모델과 살펴보기

private struct ModelGroup: View {
    let engine: PlopData.Engine
    @Environment(Plop.self) private var plop

    var body: some View {
        let isPro = plop.settings.depth == .pro
        SettingGroup(say("모델"), hint: isPro ? say("새로 나온 모델은 이름을 적어 더할 수 있어요.") : nil) {
            ForEach(engine.models) { model in
                LongRow(model.name, [model.title == model.name ? nil : model.title, model.note].compactMap(\.self).joined(separator: " · ")) {
                    // 이름만 있는 것이 손수 더한 것이다
                    if isPro, model.title == nil {
                        GlassButton(.close, say("\(model.name) 빼기"), size: .small) { plop.set(model: model.id, of: engine.id, on: false) }
                    }
                }
            }
            if isPro { AddLine(say("모델 이름")) { plop.set(model: $0, of: engine.id, on: true) } }
        }
        .here("models")
    }
}

private struct Checkup: View {
    let engine: PlopData.Engine
    @Environment(Plop.self) private var plop
    @State private var found: String?
    @State private var isLooking = false

    var body: some View {
        SettingGroup(say("안 될 때")) {
            Row(say("무엇이 문제인지 살펴보기")) {} tail: {
                if isLooking {
                    PlopDesign.Mark.running
                } else {
                    GlassButton(say("살펴보기"), size: .small, action: look)
                }
            }
            if let found {
                Text(found).type(.sub).foregroundStyle(Tone.muted).textSelection(.enabled)
                    .frame(maxWidth: .infinity, alignment: .leading)
                    .padding(.horizontal, Space.row).padding(.vertical, Space.medium)
            }
        }
        .here("checkup")
    }

    private func look() {
        isLooking = true
        Task {
            found = await plop.checkup(engine: engine.id)
            isLooking = false
        }
    }
}
