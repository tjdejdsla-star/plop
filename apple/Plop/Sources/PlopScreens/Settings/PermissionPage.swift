import PlopData
import PlopDesign
import PlopStore
import SwiftUI

/// AI 가 어디까지 스스로 하나. 한 겹 아래 쪽은 `at` 이 "/" 로 시작한다.
struct PermissionPage: View {
    @Environment(\.settingAt) private var at

    var body: some View {
        switch at {
        case "/log"?: PassedPage()
        case "/grants"?: GrantPage()
        case "/engines"?: LevelEngines()
        case "/places"?: LevelPlaces()
        case "/mac"?: SettingPage(say("이 Mac 의 권한")) { MacDoors() }
        case let at? where at.hasPrefix("/kind/"): KindPage(id: String(at.dropFirst(6)))
        default: PermissionHome()
        }
    }
}

extension Level {
    /// 고르는 자리에 적는 뜻.
    var about: String {
        switch self {
        case .read: say("읽기만 하고 바꾸지 않아요")
        case .basic: say("처음 한 번만 묻고 기억해요. 설치는 매번 물어봐요")
        case .manual: say("종류마다 내가 정한 대로 해요")
        case .auto: say("묻지 않고 해요. 설치와 외부 전송은 AI가 먼저 검토해요")
        case .full: say("편집과 일반 설치는 바로 해요. 원본 삭제, 결제 같은 일은 물어봐요")
        }
    }

    /// 이름 앞의 그림. Super 만 있다.
    var icon: Icon? { self == .full ? .shield : nil }
}

private struct PermissionHome: View {
    @Environment(Plop.self) private var plop
    @Environment(\.go) private var go

    var body: some View {
        SettingPage(Place.Setting.permission.title) {
            SettingLoaded(plop.settings.permission) { permission in
                LevelGroup(now: permission.level)
                if permission.level == .manual { KindTable(permission: permission) }
                SettingGroup {
                    door(say("권한 기록"), "/log")
                    if let count = plop.settings.grants.value?.count, count > 0 { door(say("허용한 항목"), "/grants", note: say("\(count)개")) }
                    if !Taste.isMac { door(say("AI 마다"), "/engines") }
                }
                if Taste.isMac { SettingFold(say("AI 마다"), holding: ["engines"]) { EngineLevels(permission: permission) } }
                SettingFold(holding: ["wait"]) {
                    SettingGroup(hint: say("그때까지 답이 없으면 그 일은 하지 않고 넘어가요.")) {
                        let places = permission.projects.count + permission.threads.count
                        door(say("프로젝트와 스레드마다"), "/places", note: places > 0 ? say("\(places)개") : nil)
                        if Taste.isMac { door(say("macOS 가 묻는 권한"), "/mac") }
                        ValueRow(say("답을 기다리는 시간"), Binding { permission.wait } set: { plop.wait(minutes: $0) }, Self.waits(permission.wait)).here("wait")
                    }
                }
            }
        }
        .task { await plop.settings.grants.watch() }
    }

    private func door(_ title: String, _ at: String, note: String? = nil) -> some View {
        Row(title, note: note, opens: true, action: { go(.settings(.permission, at: at)) })
    }

    /// 본체는 5분부터 170분까지 받는다.
    private static func waits(_ now: Int) -> [Choice<Int>] {
        Set([10, 30, 60, 120, now]).sorted().map { minutes in
            Choice(minutes, Duration.seconds(minutes * 60).formatted(.units(allowed: [.hours, .minutes], width: .wide)))
        }
    }
}

// MARK: - 단계

/// 네 단계. 아이폰은 나란한 알약, Mac 은 뜻까지 적은 줄이다. 넓게 여는 둘은 한 번 더 묻는다.
private struct LevelGroup: View {
    let now: Level
    @Environment(Plop.self) private var plop
    @State private var asked = Level.auto
    @State private var isAsking = false

    var body: some View {
        faces.here("level").confirm($isAsking, question, yes: say("켜기")) {
            Task {
                if asked == .full, !(await Owner.confirm(say("Super 를 켜려고 해요"))) { return }
                plop.set(level: asked, for: .everywhere)
            }
        }
    }

    @ViewBuilder private var faces: some View {
        if Taste.isMac {
            Rows { ForEach(levels, id: \.self) { level in LevelRow(level: level, isPicked: level == now) { choose(level) } } }
        } else {
            VStack(alignment: .leading, spacing: 10) {
                LevelBar(Binding { now } set: { choose($0) }, levels.map { .init($0, $0.name, $0.icon) })
                Text(now.about).type(.sub).foregroundStyle(Tone.muted).fixedSize(horizontal: false, vertical: true)
            }
            .padding(.top, 18)
        }
    }

    private var levels: [Level] { Level.allCases.filter { $0 != .read || now == .read } }

    private var question: String {
        asked == .full ? say("Super 를 켤까요? 다른 폴더의 파일도 고칠 수 있고, 모든 것을 되돌릴 수 있는 건 아니에요") : say("Auto 를 켤까요? 이제부터 묻지 않고 해요")
    }

    private func choose(_ level: Level) {
        guard level != now else { return }
        if level >= .auto { (asked, isAsking) = (level, true) } else { plop.set(level: level, for: .everywhere) }
    }
}

/// Mac 의 단계 한 줄. 이름을 굵게, 고른 줄에 체크.
private struct LevelRow: View {
    let level: Level
    let isPicked: Bool
    let choose: () -> Void

    var body: some View {
        RowButton(action: choose) {
            HStack(spacing: 14) {
                VStack(alignment: .leading, spacing: 3) {
                    HStack(spacing: 7) {
                        if let icon = level.icon { Glyph(icon, 13) }
                        Text(level.name).type(.row, .semibold)
                    }
                    .foregroundStyle(Tone.strong)
                    Text(level.about).type(.sub).foregroundStyle(Tone.faint).fixedSize(horizontal: false, vertical: true)
                }
                .frame(maxWidth: .infinity, alignment: .leading)
                if isPicked { Glyph(.check, 12, .semibold).foregroundStyle(Tone.strong).transition(.opacity) }
            }
            .padding(.horizontal, Space.row)
            .frame(minHeight: 56)
        }
        .feel(isPicked)
        .accessibilityAddTraits(isPicked ? .isSelected : [])
    }
}

/// AI 마다 다르게 정하는 쪽.
private struct LevelEngines: View {
    @Environment(Plop.self) private var plop

    var body: some View {
        SettingPage(say("AI 마다")) { SettingLoaded(plop.settings.permission) { EngineLevels(permission: $0) } }
    }
}

private struct EngineLevels: View {
    let permission: Permission
    @Environment(Plop.self) private var plop

    var body: some View {
        // AI 를 찾는 데는 몇 초가 걸리기도 한다. 그동안 이름만 있고 아래가 비어 보이지 않게 뼈대를 둔다
        SettingGroup(icons: true) {
            if let engines {
                ForEach(engines) { engine in
                    PlaceRow(engine.name, permission.engines[engine.id], ai: engine.ai) { plop.set(level: $0, for: .engine(engine.id)) }
                }
            } else {
                SkeletonRows(3, tall: false)
            }
        }
        .here("engines")
        .task { await plop.settings.engines.watch() }
        .task { await plop.settings.accounts.watch() }
    }

    /// 아직 모르면 nil.
    private var engines: [PlopData.Engine]? {
        guard let all = plop.settings.engines.value else { return nil }
        return Family.all(all, plop.settings.accounts.value ?? []).map(\.engine).filter { $0.link == .ready || permission.engines[$0.id] != nil }
    }
}

/// 전체와 다르게 정한 프로젝트와 스레드.
private struct LevelPlaces: View {
    @Environment(Plop.self) private var plop
    @State private var isAdding = false

    var body: some View {
        SettingPage(say("프로젝트와 스레드마다"), lead: say("여기에 없는 곳은 고른 단계를 따라요.")) {
            SettingLoaded(plop.settings.permission) { permission in
                SettingGroup {
                    ForEach(permission.projects.keys.sorted(), id: \.self) { name in
                        PlaceRow(name, permission.projects[name]) { plop.set(level: $0, for: .project(name)) }
                    }
                    ForEach(permission.threads.keys.sorted(), id: \.self) { id in
                        PlaceRow(title(of: id), permission.threads[id]) { plop.set(level: $0, for: .thread(id)) }
                    }
                    let free = free(permission)
                    if !free.isEmpty {
                        Row(say("프로젝트 더하기"), .plus, action: { isAdding = true })
                            .popup($isAdding) {
                                MenuList(free.map { name in MenuItem(name) { plop.set(level: permission.level, for: .project(name)) } })
                            }
                    }
                }
            }
        }
        .task { await plop.projects.cards.watch() }
        .task { await plop.threads.bench.watch() }
    }

    private func free(_ permission: Permission) -> [String] { (plop.projects.cards.value ?? []).map(\.name).filter { permission.projects[$0] == nil } }

    private func title(of thread: Int) -> String {
        plop.threads.bench.value?.first { $0.id == thread }?.title ?? say("스레드 \(thread)")
    }
}

/// 한 곳의 단계. 따로 정한 것을 없애면 전체를 따른다.
private struct PlaceRow: View {
    let title: String
    let level: Level?
    let ai: AI?
    let set: (Level?) -> Void
    @State private var isOpen = false

    init(_ title: String, _ level: Level?, ai: AI? = nil, set: @escaping (Level?) -> Void) {
        self.title = title
        self.level = level
        self.ai = ai
        self.set = set
    }

    var body: some View {
        Row(title, action: { isOpen = true }) {
            if let ai { EngineDot(ai.dot, side: pick(7, 8)).frame(width: pick(nil, PlopDesign.Mark.slot)).accessibilityHidden(true) }
        } tail: {
            HStack(spacing: pick(5, Space.tight)) {
                Text(level?.name ?? say("따로 정하지 않음")).type(.sub).foregroundStyle(isOpen || level != nil ? Tone.strong : pick(Tone.muted, Tone.faint))
                Glyph(pick(.down, .choose), pick(9, 10), .semibold).foregroundStyle(pick(Tone.faint, Tone.trace))
            }
            .popup($isOpen) {
                MenuList(
                    [MenuItem(say("따로 정하지 않음"), chosen: level == nil) { set(nil) }],
                    Level.allCases.filter { $0 != .full }.map { one in MenuItem(one.name, sub: one.line, chosen: one == level) { set(one) } })
            }
        }
    }
}

nonisolated extension SettingItem {
    static var permission: [SettingItem] {
        let all = [
            SettingItem(.permission, at: "level", say("권한 단계"), "Basic Manual Auto Super Read " + say("허락 자동 승인 물어보기 읽기만")),
            SettingItem(.permission, at: "/log", say("권한 기록"), say("거절 자동 허용 내역")),
            SettingItem(.permission, at: "/grants", say("허용한 항목"), say("기억한 허용 지우기 다시 묻기 취소")),
            SettingItem(.permission, at: pick("engines", "/engines"), say("AI 마다의 권한"), say("클로드 코덱스 제미나이 단계")),
            SettingItem(.permission, at: "/places", say("프로젝트마다의 권한"), say("스레드 단계 예외")),
            SettingItem(.permission, at: "wait", say("답을 기다리는 시간"), say("시간 초과 대기")),
        ]
        guard Taste.isMac else { return all }
        return all + [SettingItem(.permission, at: "/mac", say("이 Mac 의 권한"), say("손쉬운 사용 화면 기록 전체 디스크 자동화 폴더 접근"))]
    }
}

#Preview { SettingView(.permission).furnished(by: .sample) }
