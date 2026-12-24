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
        Leaf(say("프로젝트"), .plain) { Loaded(plop.projects.cards) { ProjectList(all: $0) } wait: { LinesWait() } }
        #endif
    }
}

/// 프로젝트에 하는 것. 목록의 메뉴와 방의 메뉴가 같다.
struct ProjectActs {
    let name: String
    let isPinned: Bool
    let plop: Plop
    let go: Go
    let rename: () -> Void
    /// 지운 뒤에 갈 데(방에서 지웠을 때).
    var gone: () -> Void = {}

    var groups: [[MenuItem]] {
        [more + [MenuItem(say("이름 바꾸기"), .rename, action: rename)], [MenuItem(say("지우기"), .trash, isDanger: true, action: delete)]]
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
        ]]
    }

    var more: [MenuItem] {
        let isMuted = plop.settings.notice?.mutedProjects.contains(name) ?? false
        return [
            MenuItem(say("새 스레드"), .write) { go(.newThread(project: name)) },
            MenuItem(isPinned ? say("고정 풀기") : say("고정"), isPinned ? .unpin : .pin) { plop.pin(project: name, !isPinned) },
            MenuItem(isMuted ? say("알림 다시 받기") : say("알림 조용히"), isMuted ? .bell : .mute) { plop.mute(project: name, !isMuted) },
        ]
    }

    private func delete() {
        plop.delete(project: name)
        gone()
    }
}
