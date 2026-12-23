import PlopData
import PlopDesign
import PlopStore
import SwiftUI

/// AI 가 어디까지 스스로 하나.
struct PermissionPage: View {
    enum Part: String { case level, kinds, grants, log, mac }

    var body: some View {
        SettingParts(say("권한"), parts) { part in
            switch part {
            case .level: LevelPart()
            case .kinds: KindPart()
            case .grants: GrantPart()
            case .log: PassedPart()
            case .mac: MacDoors()
            }
        }
    }

    private var parts: [Choice<Part>] {
        let all = [
            Choice(Part.level, say("권한 단계")), Choice(.kinds, say("항목")), Choice(.grants, say("허용한 것")), Choice(.log, say("기록")),
        ]
        return Taste.isMac ? all + [Choice(.mac, say("이 Mac"))] : all
    }
}

extension Level {
    /// 고르는 자리에 적는 뜻.
    var about: String {
        switch self {
        case .read: say("읽기만 하고 바꾸지 않아요")
        case .basic: say("처음 한 번만 묻고 기억해요. 설치는 매번 물어봐요")
        case .manual: say("종류마다 내가 정한 대로 해요")
        case .auto: say("묻지 않고 해요. 설치와 외부 전송은 AI 가 먼저 검토해요")
        case .full: say("편집과 일반 설치는 바로 해요. 원본 삭제, 결제 같은 일은 물어봐요")
        }
    }
}

// MARK: - 단계

private struct LevelPart: View {
    @Environment(Plop.self) private var plop

    var body: some View {
        SettingLoaded(plop.settings.permission) { permission in
            SettingGroup(say("AI 가 스스로 하는 만큼")) {
                ForEach(Level.allCases.filter { $0 != .read || permission.level == .read }, id: \.self) { level in
                    LevelRow(level: level, isPicked: level == permission.level)
                }
            }
            .here("level.pick")
            SettingGroup(hint: say("그때까지 답이 없으면 그 일은 하지 않고 넘어가요.")) {
                ValueRow(say("답을 기다리는 시간"), Binding { permission.wait } set: { plop.wait(minutes: $0) }, Self.waits(permission.wait))
            }
            .here("level.wait")
            LevelPlaces(permission: permission)
        }
    }

    /// 본체는 5분부터 170분까지 받는다.
    private static func waits(_ now: Int) -> [Choice<Int>] {
        Set([10, 30, 60, 120, now]).sorted().map { minutes in
            Choice(minutes, Duration.seconds(minutes * 60).formatted(.units(allowed: [.hours, .minutes], width: .wide)))
        }
    }
}

/// 단계 하나. 넓게 여는 둘은 그 줄에서 한 번 더 묻는다.
private struct LevelRow: View {
    let level: Level
    let isPicked: Bool
    @Environment(Plop.self) private var plop
    @State private var isAsking = false

    var body: some View {
        PickRow(level.name, level.about, isPicked: isPicked) {
            guard !isPicked else { return }
            if level >= .auto { isAsking = true } else { plop.set(level: level, for: .everywhere) }
        }
        .confirm($isAsking, question, yes: say("켜기")) {
            Task {
                if level == .full, !(await Owner.confirm(say("Super 를 켜려고 해요"))) { return }
                plop.set(level: level, for: .everywhere)
            }
        }
    }

    private var question: String {
        level == .full ? say("Super 를 켤까요? 다른 폴더의 파일도 고칠 수 있고, 모든 것을 되돌릴 수 있는 건 아니에요") : say("Auto 를 켤까요? 이제부터 묻지 않고 해요")
    }
}

/// 전체와 다르게 정한 곳들.
private struct LevelPlaces: View {
    let permission: Permission
    @Environment(Plop.self) private var plop
    @State private var isAdding = false

    var body: some View {
        // AI 를 찾는 데는 몇 초가 걸리기도 한다. 그동안 이름만 있고 아래가 비어 보이지 않게 뼈대를 둔다
        if engines != [] {
            SettingGroup(say("AI 마다"), icons: true) {
                if let engines {
                    ForEach(engines) { engine in
                        PlaceRow(engine.name, permission.engines[engine.id], ai: engine.ai) { plop.set(level: $0, for: .engine(engine.id)) }
                    }
                } else {
                    SkeletonRows(2, tall: false)
                }
            }
            .here("level.engines")
        }
        SettingGroup(say("프로젝트와 스레드마다"), hint: say("여기에 없는 곳은 위에서 고른 단계를 따라요.")) {
            ForEach(permission.projects.keys.sorted(), id: \.self) { name in
                PlaceRow(name, permission.projects[name]) { plop.set(level: $0, for: .project(name)) }
            }
            ForEach(permission.threads.keys.sorted(), id: \.self) { id in
                PlaceRow(title(of: id), permission.threads[id]) { plop.set(level: $0, for: .thread(id)) }
            }
            if permission.projects.isEmpty, permission.threads.isEmpty { Row(say("따로 정한 곳이 없어요")) }
        } tail: {
            if !free.isEmpty {
                GlassButton(.plus, say("프로젝트 더하기"), size: .small) { isAdding = true }
                    .popup($isAdding) {
                        MenuList(free.map { name in MenuItem(name) { plop.set(level: permission.level, for: .project(name)) } })
                    }
            }
        }
        .here("level.places")
        .task { await plop.settings.engines.watch() }
        .task { await plop.settings.accounts.watch() }
        .task { await plop.projects.cards.watch() }
        .task { await plop.threads.bench.watch() }
    }

    /// 아직 모르면 nil.
    private var engines: [PlopData.Engine]? {
        guard let all = plop.settings.engines.value else { return nil }
        return Family.all(all, plop.settings.accounts.value ?? []).map(\.engine).filter { $0.link == .ready || permission.engines[$0.id] != nil }
    }
    private var free: [String] { (plop.projects.cards.value ?? []).map(\.name).filter { permission.projects[$0] == nil } }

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
            if let ai { EngineDot(ai.dot).frame(width: PlopDesign.Mark.slot).accessibilityHidden(true) }
        } tail: {
            HStack(spacing: 5) {
                Text(level?.name ?? say("전체를 따름")).type(.sub).foregroundStyle(isOpen ? Tone.strong : Tone.faint)
                Glyph(.choose, 10, .semibold).foregroundStyle(Tone.trace)
            }
            .popup($isOpen) {
                MenuList(
                    [MenuItem(say("전체를 따름"), chosen: level == nil) { set(nil) }],
                    Level.allCases.filter { $0 != .full }.map { one in MenuItem(one.name, sub: one.line, chosen: one == level) { set(one) } })
            }
        }
    }
}

nonisolated extension SettingItem {
    static var permission: [SettingItem] {
        let all = [
            SettingItem(.permission, at: "level.pick", say("권한 단계"), "Basic Manual Auto Super Read " + say("허락 자동 승인 물어보기 읽기만")),
            SettingItem(.permission, at: "level.wait", say("답을 기다리는 시간"), say("시간 초과 대기")),
            SettingItem(.permission, at: "level.engines", say("AI 마다의 권한"), say("클로드 코덱스 제미나이 단계")),
            SettingItem(.permission, at: "level.places", say("프로젝트마다의 권한"), say("스레드 단계 예외")),
            SettingItem(.permission, at: "kinds", say("권한 항목"), say("폴더 설치 지우기 보내기 올리기 비밀 파일 실행 묻기 막기")),
            SettingItem(.permission, at: "grants", say("허용한 것"), say("기억한 허용 거두기 다시 묻기 취소")),
            SettingItem(.permission, at: "log", say("권한 기록"), say("거절 자동 허용 내역")),
        ]
        guard Taste.isMac else { return all }
        return all + [SettingItem(.permission, at: "mac", say("이 Mac 의 권한"), say("손쉬운 사용 화면 기록 전체 디스크 자동화 폴더 접근"))]
    }
}

#Preview { SettingView(.permission).furnished(by: .sample) }
