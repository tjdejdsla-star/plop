import PlopData
import PlopDesign
import PlopStore
import SwiftUI

/// 스레드 위 막대의 "…". 고를 것은 한 겹 들어가서 고르고, 적거나 물을 것이 있으면 `ask` 로 창을 연다(`ThreadDeed`).
struct ThreadTools {
    let chat: OpenChat
    let plop: Plop
    let go: Go
    let apart: Go?
    let leave: Leave?
    let ask: (ThreadDeed.Kind) -> Void

    var groups: [[MenuItem]] { [mine, place, work, away] }

    private var id: Int { chat.id }
    private var head: Chat? { chat.chat }

    private var mine: [MenuItem] {
        let isPinned = head?.isPinned == true
        return [
            MenuItem(isPinned ? say("고정 풀기") : say("맨 위에 고정"), isPinned ? .unpin : .pin) { plop.pin(thread: id, !isPinned) },
            MenuItem(say("안 읽음으로"), .unread) { plop.unseen(thread: id) },
            ThreadLines.quiet(id, plop),
        ]
    }

    private var place: [MenuItem] {
        var out = [
            MenuItem(say("다른 프로젝트로"), .move, under: ThreadLines.projects(but: head?.project, plop) { plop.move(threads: [id], to: $0) }),
            MenuItem(say("이름 바꾸기"), .rename) { ask(.rename) },
            MenuItem(head?.note == nil ? say("메모 남기기") : say("메모 고치기"), .memo) { ask(.note) },
            MenuItem(say("권한"), .shield, under: ThreadLines.levels(id, plop) { ask(.level($0)) }),
        ]
        if head?.later == nil {
            out.append(MenuItem(say("나중에 하기"), .history, under: ThreadLines.times { plop.later(thread: id, until: $0) } other: { ask(.later) }))
        } else {
            out.append(MenuItem(say("지금 하기"), .history) { plop.later(thread: id, until: nil) })
        }
        return out
    }

    private var work: [MenuItem] {
        var out: [MenuItem] = apart.map { apart in [MenuItem(say("새 창에서 열기"), .open) { apart(.thread(id)) }] } ?? []
        if let project = head?.project { out.append(MenuItem(say("프로젝트 방 열기"), .project, sub: project) { go(.room(project)) }) }
        if let job = chat.lastJob {
            out.append(MenuItem(say("바뀐 것 보기"), .steps) { go(.changes(job)) })
            #if os(macOS)
            out.append(MenuItem(say("터미널에서 이어 하기"), .web) { terminal(job) })
            #endif
        }
        out.append(MenuItem(say("작업 폴더 열기"), .folder) { go(.folder("", in: "thread:\(id)")) })
        out.append(MenuItem(say("내보내기"), .share, under: [export]))
        return out
    }

    private var export: [MenuItem] {
        var out = [
            MenuItem(say("글 파일로"), .file, sub: say("나눈 말과 결과를 한 파일에")) { ask(.export) },
            MenuItem(say("글로 복사"), .copy) { BubbleHand.copy(chat.script, plop) },
        ]
        if let job = chat.lastJob {
            out.append(
                MenuItem(say("결과 링크 복사"), .link, sub: say("7일 동안 누구나 볼 수 있어요")) {
                    Task { if let url = await plop.link(job: job) { BubbleHand.copy(url.absoluteString, plop) } }
                })
        }
        return out
    }

    /// 치운 스레드의 화면에 남지 않고 열었던 데로 돌아간다. 되돌리기는 그 화면에도 떠 있다.
    private var away: [MenuItem] {
        [
            MenuItem(say("보관"), .archive) {
                plop.archive(threads: [id])
                leave?()
            },
            MenuItem(say("지우기"), .trash, isDanger: true) {
                if plop.isAtWork(chat.lastJob) { return ask(.delete) }
                plop.delete(threads: [id])
                leave?()
            },
        ]
    }

    private func terminal(_ job: Int) {
        Task { if let name = await plop.terminal(job: job) { go(.terminal(name)) } }
    }
}

extension View {
    /// 스레드의 "…" 에서 고른 뒤에 뜨는 창. 메뉴에 넣을 것도 미리 받아 둔다.
    func threadAsks(_ asked: Binding<ThreadDeed.Kind?>, _ chat: OpenChat, _ plop: Plop, leave: Leave?) -> some View {
        background {
            if let kind = asked.wrappedValue {
                ThreadDeed(kind: kind, thread: chat.id, title: chat.chat?.title ?? "", job: chat.lastJob, gone: { leave?() }) { asked.wrappedValue = nil }.id(kind)
            }
        }
        .onAppear {
            plop.projects.cards.know()
            plop.settings.permission.know()
        }
    }
}
