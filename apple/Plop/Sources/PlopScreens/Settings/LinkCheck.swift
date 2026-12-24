#if os(iOS)
import PlopDesign
import PlopLink
import PlopStore
import SwiftUI

/// 폰에서 컴퓨터까지의 길을 셋으로 나눈 것. 어디가 막혔는지.
struct LinkPath {
    enum Step: Equatable {
        case wait, run, good
        case bad(String)
    }

    let steps: [Step]
    static let names = [say("인터넷"), say("중계"), "Mac"]

    init(_ links: Links?, _ reach: Plop.Reach) {
        // 이은 것 없이 주소로 바로 닿은 자리(연습)에서는 이음이 쉬고 있어도 길은 살아 있다
        let state = if let links, links.state != .resting { links.state } else { Self.state(reach) }
        steps = Self.steps(state)
    }

    /// 처음 막힌 데의 이름.
    var stuck: String? { zip(Self.names, steps).first { $0.1.isBad }?.0 }

    private static func state(_ reach: Plop.Reach) -> LinkState {
        switch reach {
        case .joining: .connecting
        case .live: .connected(.wifi)
        case .away: .apart(.computerOff)
        case .unpaired: .apart(.forgotten)
        }
    }

    private static func steps(_ state: LinkState) -> [Step] {
        switch state {
        case .resting: [.wait, .wait, .wait]
        case .connecting: [.good, .run, .wait]
        case .connected: [.good, .good, .good]
        case .apart(.phoneOffline):
            [.bad(say("이 아이폰이 인터넷에 붙어 있지 않아요")), .bad(say("인터넷부터 이어 주세요")), .bad(say("인터넷부터 이어 주세요"))]
        case .apart(.relayDown): [.good, .bad(say("중계에 닿지 않아요")), .bad(say("중계부터 닿아야 봐요"))]
        case .apart(.computerOff): [.good, .good, .bad(say("Mac이 꺼졌거나 plop이 멈췄어요"))]
        case .apart(.forgotten): [.good, .good, .bad(say("연결이 지워졌어요. 다시 연결해 주세요"))]
        case .apart(let trouble): [.good, .good, .bad(trouble.say)]
        }
    }

    var record: String {
        let lines = zip(zip(Self.names, [say("이어져 있어요"), say("닿았어요"), say("plop 이 답했어요")]), steps).map { name, step in
            let word = switch step {
            case .wait: "-"
            case .run: say("보는 중")
            case .good: name.1
            case .bad(let why): why
            }
            return "\(name.0): \(word)"
        }
        let head = [say("plop \(Bundle.main.version) 연결 점검"), Date.now.formatted(date: .numeric, time: .standard)]
        return (head + lines).joined(separator: "\n")
    }
}

extension LinkPath.Step {
    var isBad: Bool { if case .bad = self { true } else { false } }
}

/// Mac 쪽의 "연결 점검" 줄. 막혔으면 막힌 데의 이름을 보인다.
struct CheckDoor: View {
    @Environment(Links.self) private var links: Links?
    @Environment(Plop.self) private var plop

    var body: some View { Door(say("연결 점검"), .pulse, .settings(.phones, at: "/check"), note: LinkPath(links, plop.reach).stuck) }
}

struct LinkCheck: View {
    @Environment(Links.self) private var links: Links?
    @Environment(Plop.self) private var plop
    @State private var isBusy = false

    var body: some View {
        let path = LinkPath(links, plop.reach)
        SettingPage(say("연결 점검")) {
            SettingGroup {
                ForEach(Array(zip(LinkPath.names, path.steps)), id: \.0) { name, step in
                    Row(name, sub: why(step)) { EmptyView() } tail: { mark(isBusy ? .run : step) }
                }
            }
            SettingGroup {
                Row(isBusy ? say("점검하는 중") : say("다시 점검"), action: look) { EmptyView() } tail: { if isBusy { PlopDesign.Mark.running } }.disabled(isBusy)
                Row(say("기록 복사"), action: { copy(path) }) { EmptyView() } tail: { Glyph(.copy, 14).foregroundStyle(Tone.faint) }.disabled(isBusy)
            }
            if !isBusy, path.stuck != nil {
                SettingGroup(say("흔한 까닭")) {
                    LongRow(say("Mac 전원"), say("Mac이 잠들어 있으면 깨워 주세요.")) {}
                    LongRow(say("plop 실행"), say("Mac 메뉴 막대에 plop 아이콘이 있는지 확인하세요.")) {}
                    LongRow(say("네트워크"), say("집 밖에서는 Mac의 중계 연결을 확인하세요.")) {}
                }
            }
        }
    }

    private func why(_ step: LinkPath.Step) -> String? { if !isBusy, case .bad(let why) = step { why } else { nil } }

    @ViewBuilder private func mark(_ step: LinkPath.Step) -> some View {
        switch step {
        case .wait: EmptyView()
        case .run: PlopDesign.Mark.running
        case .good: Glyph(.check, 14, .semibold).foregroundStyle(Tone.strong).accessibilityLabel(say("잘 돼요"))
        case .bad: Glyph(.close, 14, .semibold).foregroundStyle(Tone.faint).accessibilityLabel(say("안 돼요"))
        }
    }

    /// 다시 이어 본다. 이어지거나 막힌 데가 나올 때까지, 길어도 열 번만 본다.
    private func look() {
        isBusy = true
        links?.retry()
        Task {
            for turn in 0..<10 {
                try? await Task.sleep(for: .milliseconds(600))
                if turn > 0, !LinkPath(links, plop.reach).steps.contains(.run) { break }
            }
            withAnimation(Move.small) { isBusy = false }
        }
    }

    private func copy(_ path: LinkPath) {
        Sender.copy(path.record)
        plop.remark(say("기록을 복사했어요"))
    }
}
#endif
