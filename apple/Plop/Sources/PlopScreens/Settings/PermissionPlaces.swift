import PlopData
import PlopDesign
import PlopStore
import SwiftUI

/// AI 마다 다르게 정하는 쪽.
struct LevelEngines: View {
    @Environment(Plop.self) private var plop
    @Environment(\.ask) private var ask

    var body: some View {
        SettingPage(say("AI 마다")) {
            SettingLoaded(plop.settings.permission, failed: say("권한 설정을 불러오지 못했어요.")) { permission in
                EngineLevels(permission: permission) { engine in
                    ask(Level.full.question, Level.full.about, yes: say("켜기")) { plop.open(level: .full, for: .engine(engine.id)) }
                }
            }
        }
    }
}

/// AI 하나마다 단계를 고르는 줄들. Super 를 켜기 전에는 `askFull` 로 묻는다.
struct EngineLevels: View {
    let permission: Permission
    let askFull: (PlopData.Engine) -> Void
    @Environment(Plop.self) private var plop

    var body: some View {
        // AI 를 찾는 데는 몇 초가 걸리기도 한다. 그동안 이름만 있고 아래가 비어 보이지 않게 뼈대를 둔다
        SettingGroup(icons: true) {
            if let engines {
                ForEach(engines) { engine in
                    PlaceRow(engine.name, permission.engines[engine.id], Level.allCases.filter { $0 != .read }, ai: engine.ai) { level in
                        if level == .full { askFull(engine) } else { plop.set(level: level, for: .engine(engine.id)) }
                    }
                    .help(say("정하지 않은 AI 는 위 단계를 따라요."))
                }
            } else {
                SkeletonRows(3, tall: false)
            }
        }
        .here("engines")
        .task { await plop.settings.engines.watch() }
    }

    /// 계정마다 한 줄. 아직 모르면 nil.
    private var engines: [PlopData.Engine]? {
        guard let all = plop.settings.engines.value else { return nil }
        return all.all.filter { !$0.isHidden && $0.isUsable || permission.engines[$0.id] != nil }
    }
}

/// 전체와 다르게 정한 프로젝트와 스레드.
struct LevelPlaces: View {
    @Environment(Plop.self) private var plop
    @Environment(\.ask) private var ask

    var body: some View {
        SettingPage(say("프로젝트와 스레드마다"), lead: say("여기에 없는 곳은 고른 단계를 따라요.")) {
            SettingLoaded(plop.settings.permission, failed: say("권한 설정을 불러오지 못했어요.")) { permission in
                SettingGroup {
                    ForEach(permission.projects.keys.sorted(), id: \.self) { name in
                        PlaceRow(name, permission.projects[name], Level.allCases) { set($0, for: .project(name)) }
                    }
                    ForEach(permission.threads.keys.sorted(), id: \.self) { id in
                        PlaceRow(title(of: id), permission.threads[id], Level.allCases) { set($0, for: .thread(id)) }
                    }
                    let free = free(permission)
                    if !free.isEmpty {
                        Menu {
                            ForEach(free, id: \.self) { name in Button(name) { plop.set(level: permission.level, for: .project(name)) } }
                        } label: {
                            Row(say("프로젝트 더하기"), .plus)
                        }
                        .menuStyle(.button)
                        .buttonStyle(.plain)
                        .menuIndicator(.hidden)
                    }
                }
            }
        }
        .task { await plop.projects.cards.watch() }
        .task { await plop.threads.bench.watch() }
    }

    private func set(_ level: Level?, for reach: API.Reach) {
        guard let level, level >= .auto else { return plop.set(level: level, for: reach) }
        ask(level.question, level.about, yes: say("켜기")) { plop.open(level: level, for: reach) }
    }

    private func free(_ permission: Permission) -> [String] { (plop.projects.cards.value ?? []).map(\.name).filter { permission.projects[$0] == nil } }

    private func title(of thread: Int) -> String {
        plop.threads.bench.value?.first { $0.id == thread }?.title ?? say("스레드 \(thread)")
    }
}

/// 한 곳의 단계. 따로 정한 것을 없애면 전체를 따른다. 줄이 아니라 단계 이름이 눌린다.
private struct PlaceRow: View {
    let title: String
    let level: Level?
    let levels: [Level]
    let ai: AI?
    let set: (Level?) -> Void

    init(_ title: String, _ level: Level?, _ levels: [Level], ai: AI? = nil, set: @escaping (Level?) -> Void) {
        self.title = title
        self.level = level
        self.levels = levels
        self.ai = ai
        self.set = set
    }

    var body: some View {
        Row(title) {
            if let ai { EngineDot(ai.dot, side: pick(7, 8)).frame(width: pick(nil, PlopDesign.Mark.slot)).accessibilityHidden(true) }
        } tail: {
            Menu {
                ChoiceLines(level, [Choice(nil, say("따로 정하지 않음"))] + levels.map { Choice($0, $0.name, $0.icon) }) { if $0 != level { set($0) } }
            } label: {
                HStack(spacing: 4) {
                    if let icon = level?.icon { Glyph(icon, 10) }
                    Text(level?.name ?? say("따로 정하지 않음")).type(.sub).lineLimit(1)
                    Glyph(.choose, 10, .semibold).foregroundStyle(Tone.trace)
                }
                .foregroundStyle(level == nil ? Tone.faint : Tone.strong)
                .padding(.vertical, 12)
                .contentShape(Rectangle())
            }
            .menuStyle(.button)
            .buttonStyle(.plain)
            .menuIndicator(.hidden)
            .fixedSize()
            // 닿는 자리는 넓게 두고 줄은 높이지 않는다
            .padding(.vertical, -12)
            .feel(level)
            .accessibilityLabel(title)
            .accessibilityValue(level?.name ?? say("따로 정하지 않음"))
        }
    }
}
