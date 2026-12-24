#if os(macOS)
import PlopData
import PlopDesign
import PlopStore
import SwiftUI

/// 컴퓨터 앞에서 보는 연결: 이 Mac 의 AI 와, plop 이 읽고 쓰는 바깥 서비스. 프로그램을 켜고 끄는 줄은 Mac 쪽에 있다.
struct LinksOnMac<More: View>: View {
    let more: More
    @State private var isLooking = false
    @Environment(Plop.self) private var plop
    @Environment(\.go) private var go

    init(@ViewBuilder more: () -> More) { self.more = more() }

    var body: some View {
        SettingPage(say("연결")) {
            SettingGroup {
                if let engines = plop.settings.engines.value {
                    let all = engines.all.filter { $0.hasWay && !$0.isHidden }
                    if all.isEmpty { Row(say("찾은 AI 가 없어요.")) }
                    ForEach(all) { EngineLinkRow(engine: $0) }
                } else {
                    Row(say("불러오는 중이에요."))
                }
            }
            .here("engines")
            if let all = plop.gear.connectors.value, !all.isEmpty {
                SettingGroup(say("plop 이 읽고 쓰는 곳")) {
                    ForEach(all) { one in
                        Row(one.name, sub: one.state == .on ? nil : say("연결이 풀려 있어요."), action: { go(.settings(.tools, at: "/links")) })
                    }
                }
            }
            if Novel.folds.isIn { SettingFold { more } }
        } tail: {
            WordButton(isLooking ? say("찾는 중") : say("다시 찾기"), step: .sub) {
                isLooking = true
                Task {
                    _ = await plop.findEngines().value
                    isLooking = false
                }
            }
            .disabled(isLooking)
        }
        .task { await plop.settings.engines.watch() }
    }
}

private struct EngineLinkRow: View {
    let engine: PlopData.Engine
    @Environment(Plop.self) private var plop

    var body: some View {
        Row(engine.name, sub: sub) {
            EngineDot(engine.ai.dot, side: 7).accessibilityHidden(true)
        } tail: {
            if engine.isBusy {
                Text(say("하는 중")).type(.sub).foregroundStyle(Tone.faint)
            } else if let fix = engine.fix {
                GlassButton(engine.fixLabel ?? say("열기"), size: .small) { plop.connect(engine: engine.id, fix) }
            } else if engine.link == .ready {
                Text(say("바로 씀")).type(.sub).foregroundStyle(Tone.faint)
            }
        }
        .help(engine.line ?? "")
    }

    private var sub: String? {
        switch engine.link {
        case .ready: nil
        case .signIn: say("로그인만 하면 됨")
        case .install: say("설치하면 씀")
        case .missing: say("없음")
        }
    }
}
#endif
