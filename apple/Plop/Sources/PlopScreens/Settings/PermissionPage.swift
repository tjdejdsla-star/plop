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

    /// 넓게 여는 단계를 켤 때의 물음. Super 는 한국어로 "를" 이 붙는다.
    var question: String { self == .full ? say("Super 를 켤까요?") : say("Auto 를 켤까요?") }
}

extension Plop {
    /// 물음에 답한 뒤 단계를 바꾼다. Super 는 이 기기의 주인인지 한 번 더 본다.
    func open(level: Level, for reach: API.Reach) {
        Task {
            if level == .full, !(await Owner.confirm(say("Super 사용 인증"))) {
                tell(say("인증 취소"))
                return
            }
            set(level: level, for: reach)
        }
    }
}

private struct PermissionHome: View {
    @Environment(Plop.self) private var plop
    @Environment(\.go) private var go
    @Environment(\.ask) private var ask
    @State private var asked: LevelAsk?

    var body: some View {
        SettingPage(Place.Setting.permission.title) {
            SettingLoaded(plop.settings.permission, failed: say("권한 설정을 불러오지 못했어요.")) { permission in
                LevelGroup(now: permission.level) { choose($0) }.here("level")
                #if os(macOS)
                if let asked { box(asked) }
                #endif
                if permission.level == .manual { KindTable(permission: permission) }
                SettingGroup {
                    door(say("권한 기록"), "/log", help: say("지난 7일 동안 plop 이 묻고 허용하고 거절한 것이에요."))
                    if Taste.isMac || permission.remembered > 0 {
                        door(say("허용한 항목"), "/grants", note: say("\(permission.remembered)개"), help: say("한 번 허용하고 기억해 둔 것이에요. 거두면 다음에 다시 물어요."))
                    }
                    if !Taste.isMac { door(say("AI 마다"), "/engines") }
                }
                if Taste.isMac {
                    SettingFold(say("AI 마다"), holding: ["engines"]) {
                        EngineLevels(permission: permission) { engine in withAnimation(Move.small) { asked = LevelAsk(level: .full, engine: engine) } }
                    }
                }
                more(permission)
            }
            .animation(Move.small, value: plop.settings.permission.value?.level)
        }
        #if DEBUG
        .task { if let level = Trial.asked { choose(level) } }
        #endif
    }

    private func more(_ permission: Permission) -> some View {
        SettingFold(holding: ["wait"]) {
            SettingGroup(hint: say("그때까지 답이 없으면 그 일은 하지 않고 넘어가요.")) {
                let places = permission.projects.count + permission.threads.count
                door(say("프로젝트와 스레드마다"), "/places", note: places > 0 ? say("\(places)개") : nil)
                if Taste.isMac { door(say("macOS 가 묻는 권한"), "/mac") }
                ValueRow(say("답을 기다리는 시간"), Binding { permission.wait } set: { plop.wait(minutes: $0) }, Self.waits(permission.wait)).here("wait")
            }
        }
    }

    private func door(_ title: String, _ at: String, note: String? = nil, help: String = "") -> some View {
        Row(title, note: note, opens: true, action: { go(.settings(.permission, at: at)) }).help(help)
    }

    /// 넓게 여는 둘은 켜기 전에 한 번 묻는다. Mac 은 고른 자리 바로 아래에서, 아이폰은 화면 가운데에서.
    private func choose(_ level: Level) {
        guard level >= .auto else {
            asked = nil
            plop.set(level: level, for: .everywhere)
            return
        }
        #if os(macOS)
        withAnimation(Move.small) { asked = LevelAsk(level: level) }
        #else
        ask(level.question, level.about, yes: say("켜기")) { plop.open(level: level, for: .everywhere) }
        #endif
    }

    #if os(macOS)
    private func box(_ asked: LevelAsk) -> some View {
        let close = { withAnimation(Move.small) { self.asked = nil } }
        // 무엇이 달라지는지는 바로 위의 그 줄에 있다. AI 하나만 바꿀 때는 줄이 멀어 여기에 적는다
        return AskBox(asked.question, asked.engine == nil ? nil : asked.level.about, yes: say("켜기")) {
            close()
            plop.open(level: asked.level, for: asked.engine.map { .engine($0.id) } ?? .everywhere)
        } no: {
            close()
        }
        .padding(.top, -6)
    }
    #endif

    /// 본체는 5분부터 170분까지 받는다.
    private static func waits(_ now: Int) -> [Choice<Int>] {
        Set([10, 30, 60, 120, now]).sorted().map { minutes in
            Choice(minutes, Duration.seconds(minutes * 60).formatted(.units(allowed: [.hours, .minutes], width: .wide)))
        }
    }
}

/// 켤지 묻고 있는 단계.
private struct LevelAsk {
    let level: Level
    var engine: PlopData.Engine?

    var question: String { engine.map { say("\($0.name) 에 Super 를 켤까요?") } ?? level.question }
}

/// 네 단계. 아이폰은 나란한 알약, Mac 은 뜻까지 적은 줄이다.
private struct LevelGroup: View {
    let now: Level
    let choose: (Level) -> Void

    var body: some View {
        if Taste.isMac {
            Rows { ForEach(levels, id: \.self) { level in LevelRow(level: level, isPicked: level == now) { press(level) } } }
        } else {
            VStack(alignment: .leading, spacing: 10) {
                LevelBar(Binding { now } set: { press($0) }, levels.map { .init($0, $0.name, $0.icon) })
                Text(now.about).type(.sub).foregroundStyle(Tone.muted).fixedSize(horizontal: false, vertical: true)
            }
            .padding(.top, 18)
        }
    }

    private var levels: [Level] { Level.allCases.filter { $0 != .read || now == .read } }

    private func press(_ level: Level) { if level != now { choose(level) } }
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
            .padding(.vertical, 6)
            .frame(minHeight: 56)
        }
        .feel(isPicked)
        .accessibilityAddTraits(isPicked ? .isSelected : [])
    }
}

nonisolated extension SettingItem {
    static var permission: [SettingItem] {
        let all = [
            SettingItem(.permission, at: "level", say("권한 단계"), "Basic Manual Auto Super Read " + say("허락 자동 승인 물어보기 읽기만 보안 허용")),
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
