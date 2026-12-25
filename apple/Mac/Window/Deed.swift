import PlopDesign
import PlopScreens
import PlopStore
import SwiftUI

/// 메뉴와 글쇠로 하는 일의 전부. 메뉴 막대, 단추의 풀이말, 도움말의 단축키가 모두 이 표에서 나온다.
enum Deed: String, CaseIterable {
    case newThread, all, apart, terminal, closeTab, reopen, closeWindow
    case home, memos, made, auto, turns, projects, record, bench
    case back, forward, find, findThread, refresh
    case list, aside, changes, larger, smaller, normal
    case nextTurn, above, below, nextTab, lastTab, stop, pin, unread, mute, folder, archive, delete
    case settings, help, keys

    var words: String {
        switch self {
        case .newThread: say("새 대화")
        case .all: say("작업 탭 열기")
        case .apart: say("스레드를 새 창에서 열기")
        case .terminal: say("터미널")
        case .closeTab: say("탭 닫기")
        case .reopen: say("닫은 탭 다시 열기")
        case .closeWindow: say("창 닫기")
        case .home: "plop"
        case .memos: say("메모")
        case .made: say("만든 것")
        case .auto: say("자동화")
        case .turns: say("내 차례")
        case .projects: say("프로젝트")
        case .record: say("대화 기록")
        case .bench: say("작업실")
        case .back: say("뒤로")
        case .forward: say("다음 작업 탭")
        case .find: say("빠른 찾기")
        case .findThread: say("스레드 찾기")
        default: rest
        }
    }

    private var rest: String {
        switch self {
        case .refresh: say("새로 고침")
        case .list: say("사이드바 보이기/가리기")
        case .aside: say("검토 창 여닫기")
        case .changes: say("바뀐 것 보기")
        case .larger: say("글자 크게")
        case .smaller: say("글자 작게")
        case .normal: say("글자 원래 크기로")
        case .nextTurn: say("다음 내 차례")
        case .above: say("앞 스레드")
        case .below: say("다음 스레드")
        case .nextTab: say("다음 탭")
        case .lastTab: say("앞 탭")
        case .stop: say("하던 일 멈추기")
        case .pin: say("고정")
        case .unread: say("안 읽음으로")
        case .mute: say("알림 끄기")
        case .folder: say("작업 폴더 열기")
        case .archive: say("보관")
        case .delete: say("지우기")
        case .settings: say("설정")
        case .help: say("plop 도움말")
        default: say("단축키")
        }
    }

    var stroke: Stroke? {
        switch self {
        case .newThread: Stroke("n")
        case .all: Stroke("t")
        case .apart: Stroke("n", [.shift, .command])
        case .terminal: Stroke("`", .control)
        case .closeTab: Stroke("w")
        case .reopen: Stroke("t", [.shift, .command])
        case .closeWindow: Stroke("w", [.shift, .command])
        case .home: Stroke("0")
        case .memos: Stroke("1")
        case .made: Stroke("2")
        case .auto: Stroke("3")
        case .turns: Stroke("5")
        case .projects: Stroke("6")
        case .record: Stroke("7")
        case .bench: Stroke("8")
        case .back: Stroke("[")
        case .forward: Stroke("]")
        case .find: Stroke("k")
        case .findThread: Stroke("f")
        case .refresh: Stroke("r")
        case .list: Stroke("s", [.control, .command])
        case .aside: Stroke("i")
        case .changes: Stroke("d")
        case .larger: Stroke("+")
        case .smaller: Stroke("-")
        case .normal: Stroke("0", [.option, .command])
        case .nextTurn: Stroke("j")
        case .above: Stroke(.upArrow, .option)
        case .below: Stroke(.downArrow, .option)
        case .nextTab: Stroke(.tab, .control)
        case .lastTab: Stroke(.tab, [.control, .shift])
        case .stop: Stroke(".")
        case .settings: Stroke(",")
        case .keys: Stroke("/")
        case .pin, .unread, .mute, .folder, .archive, .delete, .help: nil
        }
    }

    /// 단추의 풀이말에 적는 글쇠. `⌘N`
    var sign: String { stroke?.sign ?? "" }

    /// 왼쪽 메뉴를 여는 것이면 그 메뉴. 대화 기록과 작업실은 메뉴가 아니라 그 안의 큰 화면을 연다.
    var menu: Studio.Menu? { [.record, .bench].contains(self) ? nil : Studio.Menu(rawValue: rawValue) }
}

/// 글쇠 하나.
struct Stroke {
    let key: KeyEquivalent
    let mods: EventModifiers

    init(_ key: KeyEquivalent, _ mods: EventModifiers = .command) { (self.key, self.mods) = (key, mods) }

    var shortcut: KeyboardShortcut { KeyboardShortcut(key, modifiers: mods) }

    var sign: String {
        let marks: [(EventModifiers, String)] = [(.control, "⌃"), (.option, "⌥"), (.shift, "⇧"), (.command, "⌘")]
        let name =
            switch key {
            case .tab: "⇥"
            case .upArrow: "↑"
            case .downArrow: "↓"
            default: String(key.character).uppercased()
            }
        return marks.filter { mods.contains($0.0) }.map(\.1).joined() + name
    }
}

/// 메뉴 막대의 묶음. 안의 묶음 사이에는 금이 그어진다.
enum DeedGroup: CaseIterable {
    case file, look, thread

    var rows: [[Deed]] {
        switch self {
        case .file: [[.newThread, .all], [.apart, .terminal], [.closeTab, .reopen, .closeWindow]]
        case .look:
            [
                [.home, .memos, .made, .auto, .turns, .projects, .record, .bench, .back, .forward, .find, .findThread], [.refresh], [.list],
                [.aside, .changes], [.larger, .smaller, .normal],
            ]
        case .thread: [[.nextTurn, .above, .below], [.nextTab, .lastTab], [.stop], [.pin, .unread, .mute, .folder], [.archive, .delete]]
        }
    }

    var title: String {
        switch self {
        case .file: say("파일")
        case .look: say("보기")
        case .thread: say("스레드")
        }
    }
}

extension Shortcuts {
    /// 도움말에 적는 표. 메뉴에 없는 글쇠는 여기에 덧붙인다.
    static var all: [Shortcuts] {
        DeedGroup.allCases.map { group in
            Shortcuts(group.title, group.rows.flatMap(\.self).compactMap { deed in deed.stroke.map { Line(deed.words, $0.sign) } } + more(group))
        } + [
            Shortcuts(say("쓰는 칸과 카드"), [
                Line(say("보내기"), "↩"), Line(say("줄 바꾸기"), "⇧↩"), Line(say("파일이나 스레드 가리키기"), "@"), Line(say("자주 쓰는 말"), "/"),
                Line(say("카드에서 답 고르기"), "1 2 3"),
            ])
        ]
    }

    private static func more(_ group: DeedGroup) -> [Line] {
        switch group {
        case .file: Summon.current.sign.map { [Line(say("어느 앱에서나 한 줄 쓰기"), $0)] } ?? []
        case .look: [Line(say("닫기와 뒤로"), "esc"), Line(Deed.settings.words, Deed.settings.sign), Line(Deed.keys.words, Deed.keys.sign)]
        case .thread: [Line(say("탭 고르기"), "⌥⌘1 … ⌥⌘9"), Line(say("쓰는 칸 밖에서 멈추기"), "esc")]
        }
    }
}
