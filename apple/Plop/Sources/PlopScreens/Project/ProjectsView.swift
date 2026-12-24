import PlopData
import PlopDesign
import PlopStore
import SwiftUI

/// 프로젝트 목록. Mac 은 목록 곁에 고른 것의 스레드까지, 아이폰은 그 자리에서 펼쳐지는 줄. 날짜는 적지 않는다.
public struct ProjectsView: View {
    @Environment(Plop.self) private var plop

    public init() {}

    public var body: some View {
        #if os(macOS)
        ProjectsDesk()
        #else
        Leaf(say("프로젝트"), .plain) { Loaded(plop.projects.cards, asLine: Space.medium) { ProjectList(all: $0) } wait: { LinesWait() } }
        #endif
    }
}

/// 프로젝트에 하는 것. 목록의 메뉴와 방의 메뉴가 같다.
public struct ProjectActs {
    let name: String
    let isPinned: Bool
    let plop: Plop
    let go: Go
    let sure: Sure
    /// 이름을 바꾸거나 지운 뒤에 갈 데(방에서 했을 때).
    var renamed: (String) -> Void = { _ in }
    var gone: () -> Void = {}
    /// 이 메뉴의 앞에 새 스레드가 이미 있다.
    var hasStart = false
    /// 새 프로젝트를 만들 수 있는 자리면 그 칸을 연다.
    var maker: (() -> Void)?

    var groups: [[MenuItem]] {
        [more + [MenuItem(say("이름 바꾸기"), .rename, action: rename)], [MenuItem(say("지우기"), .trash, isDanger: true, action: delete)]]
    }

    /// Mac 에서 프로젝트를 오른쪽으로 누르거나 "…"을 열면 먼저 나오는 것.
    public static func desk(_ name: String, _ go: Go) -> [MenuItem] {
        [
            MenuItem(say("프로젝트 대화 열기"), .talk) { go(.room(name)) },
            MenuItem(say("새 스레드"), .write) { go(.room(name, .fresh)) },
            MenuItem(say("스레드에 나눠 맡기기"), .branch) { go(.room(name, .hand)) },
            MenuItem(say("프로젝트 메모"), .memo) { go(.room(name, .note)) },
            MenuItem(say("프로젝트 관리"), .manage) { go(.room(name, .setup)) },
        ]
    }

    /// 서랍의 줄을 길게 누르면 나오는 것.
    var held: [[MenuItem]] {
        [
            [
                MenuItem(say("프로젝트 열기"), .out) { go(.room(name)) },
                MenuItem(say("기억"), .plain) { go(.room(name, .know)) },
                MenuItem(say("이름 바꾸기"), .rename, action: rename),
                MenuItem(say("프로젝트 삭제"), .trash, action: delete),
            ],
            more,
        ]
    }

    /// 아이폰의 "…"에 먼저 나오는 셋.
    var short: [[MenuItem]] {
        [[
            MenuItem(say("기억"), .plain) { go(.room(name, .know)) },
            MenuItem(say("이름 바꾸기"), .rename, action: rename),
            MenuItem(say("프로젝트 삭제"), .trash, action: delete),
        ], more + (maker.map { maker in [MenuItem(say("새 프로젝트"), .plus, action: maker)] } ?? [])]
    }

    /// 아이폰에서 줄을 밀면 나오는 것.
    var slides: [SlideAct] {
        [SlideAct(say("이름 변경"), .rename, action: rename), SlideAct(say("삭제"), .trash, isDanger: true, action: delete)]
    }

    var more: [MenuItem] {
        let isMuted = plop.settings.notice?.mutedProjects.contains(name) ?? false
        return (hasStart ? [] : [MenuItem(say("새 스레드"), .write) { go(.newThread(project: name)) }]) + [
            MenuItem(isPinned ? say("고정 풀기") : say("고정"), isPinned ? .unpin : .pin) { plop.pin(project: name, !isPinned) },
            MenuItem(isMuted ? say("알림 다시 받기") : say("알림 조용히"), isMuted ? .bell : .mute) { plop.mute(project: name, !isMuted) },
        ]
    }

    func rename() { sure.rename(project: name, done: renamed) }
    func delete() { sure.delete(project: name, done: gone) }
}
