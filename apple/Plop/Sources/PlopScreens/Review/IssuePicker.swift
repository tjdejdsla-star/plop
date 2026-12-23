import PlopData
import PlopDesign
import PlopStore
import SwiftUI

/// 쓰는 칸의 `+` 에서 이슈나 PR 을 고른다. 주소가 글에 들어가고, 맡은 AI 는 그 내용을 읽고 시작한다.
struct IssuePicker: View {
    let pen: Pen
    let back: () -> Void
    let done: () -> Void
    @Environment(Plop.self) private var plop
    @State private var pulls = false
    @State private var words = ""

    var body: some View {
        let shelf = plop.work.issues(pulls: pulls)
        Panel(say("이슈와 PR"), back: back) {
            Chooser($pulls, [Choice(false, say("이슈")), Choice(true, say("PR"))], wide: true).padding(.horizontal, 4).padding(.bottom, 6)
            if let all = shelf.value {
                if all.count > 6 { Field($words, say("제목으로 찾기"), .search).padding(.horizontal, 4).padding(.bottom, 6) }
                let found = all.filter { words.isEmpty || $0.title.localizedCaseInsensitiveContains(words) || String($0.number) == words }
                ForEach(found) { issue in
                    PanelRow(issue.title, sub: line(issue), chosen: pen.text.contains(issue.url)) {
                        pen.put(issue.url)
                        done()
                    }
                }
                if found.isEmpty { Hint(pulls ? say("열려 있는 PR이 없어요") : say("열려 있는 이슈가 없어요")).padding(10) }
            } else if let fault = shelf.fault {
                Hint(fault.line).padding(10)
            } else {
                SkeletonRows(3)
            }
        }
        .task(id: pulls) { await plop.work.issues(pulls: pulls).watch() }
    }

    private func line(_ issue: Issue) -> String {
        let whose = issue.isPull ? (issue.isMine ? say("검토할 것") : say("내가 연 것")) : (issue.isMine ? say("나에게 맡겨진 것") : say("내가 연 것"))
        return "\(issue.repo) #\(issue.number) · \(whose)"
    }
}
