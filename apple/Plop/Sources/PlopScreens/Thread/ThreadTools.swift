import PlopData
import PlopDesign
import PlopStore
import SwiftUI

/// 위 막대의 "…" 에서 넘어가는 작은 판들.
enum ThreadPage: String, Identifiable {
    case rename, note, project, later, level, export
    var id: String { rawValue }
}

/// 스레드의 메뉴. 한 번에 끝나는 것은 바로 하고, 고를 것이 있으면 작은 판을 연다.
struct ThreadTools {
    let chat: OpenChat
    let plop: Plop
    let go: Go
    let open: (ThreadPage) -> Void

    var groups: [[MenuItem]] { [mine, place, work, away] }

    private var id: Int { chat.id }
    private var head: Chat? { chat.chat }

    private var mine: [MenuItem] {
        let isPinned = head?.isPinned == true
        return [
            MenuItem(isPinned ? say("고정 풀기") : say("고정"), isPinned ? .unpin : .pin) { plop.pin(thread: id, !isPinned) },
            MenuItem(say("안 읽음으로"), .unread) { plop.unseen(thread: id) },
            MenuItem(say("이름 바꾸기"), .rename) { open(.rename) },
            MenuItem(head?.note == nil ? say("메모 남기기") : say("메모 고치기"), .memo) { open(.note) },
        ]
    }

    private var place: [MenuItem] {
        let isMuted = plop.settings.notice?.mutedThreads.contains(id) == true
        var out: [MenuItem] = []
        if let project = head?.project { out.append(MenuItem(say("프로젝트 방 열기"), .project, sub: project) { go(.room(project)) }) }
        out.append(MenuItem(say("프로젝트로 옮기기"), .move) { open(.project) })
        if head?.later == nil {
            out.append(MenuItem(say("나중에 하기"), .history) { open(.later) })
        } else {
            out.append(MenuItem(say("지금 하기"), .history) { plop.later(thread: id, until: nil) })
        }
        out.append(MenuItem(isMuted ? say("알림 켜기") : say("알림 끄기"), isMuted ? .bell : .mute) { mute(!isMuted) })
        out.append(MenuItem(say("권한"), .shield, sub: plop.settings.permission.value?.threads[id]?.name) { open(.level) })
        return out
    }

    private var work: [MenuItem] {
        var out: [MenuItem] = []
        if let job = chat.lastJob {
            out.append(MenuItem(say("바뀐 것 보기"), .steps) { go(.changes(job)) })
            #if os(macOS)
            out.append(MenuItem(say("터미널에서 이어 하기"), .web) { terminal(job) })
            #endif
        }
        out.append(MenuItem(say("작업 폴더 열기"), .folder) { go(.folder("", in: "thread:\(id)")) })
        out.append(MenuItem(say("내보내기"), .share) { open(.export) })
        return out
    }

    private var away: [MenuItem] {
        [
            MenuItem(say("보관"), .archive) { plop.archive(threads: [id]) },
            MenuItem(say("지우기"), .trash) { plop.delete(threads: [id]) },
        ]
    }

    private func mute(_ on: Bool) {
        plop.mute(thread: id, on)
        plop.remark(on ? say("이 스레드는 내 차례만 알려요") : say("이 스레드의 소식을 다시 알려요"))
    }

    private func terminal(_ job: Int) {
        Task { if let name = await plop.terminal(job: job) { go(.terminal(name)) } }
    }
}

/// 메뉴에서 고른 작은 판. 메뉴가 있던 자리 바로 아래에 뜬다.
struct ThreadPages: View {
    @Binding var page: ThreadPage?
    let chat: OpenChat
    let plop: Plop
    @State private var saves = false

    var body: some View {
        Color.clear
            .frame(width: 44, height: 1)
            .padding(.trailing, Space.medium)
            .popup(isOpen) { if let page { panel(page) } }
            .allowsHitTesting(false)
            .fileExporter(isPresented: $saves, document: Script(chat.script), contentType: .plainText, defaultFilename: "\(chat.chat?.title ?? "plop").md") { result in
                if case .success = result { plop.remark(say("파일로 내보냈어요")) }
            }
    }

    private var isOpen: Binding<Bool> { Binding { page != nil } set: { if !$0 { page = nil } } }
    private func close() { page = nil }

    @ViewBuilder private func panel(_ page: ThreadPage) -> some View {
        switch page {
        case .rename:
            Panel { RenameField(chat.chat?.title ?? "", done: close) { plop.rename(thread: chat.id, $0) }.padding(.horizontal, 6) }
        case .note: NotePage(old: chat.chat?.note ?? "", close: close) { plop.note(thread: chat.id, $0) }
        case .project: ProjectMenu(now: chat.chat?.project) { plop.move(thread: chat.id, to: $0) }
        case .later: LaterPage(close: close) { plop.later(thread: chat.id, until: $0) }
        case .level: LevelPage(level: .constant(nil), thread: chat.id, back: close)
        case .export: ExportPage(chat: chat, plop: plop, close: close) { saves = true }
        }
    }
}

/// 이 스레드에 남겨 두는 말. 다음 일을 맡은 AI 도 같이 읽는다.
private struct NotePage: View {
    let old: String
    let close: () -> Void
    let save: (String) -> Void
    @State private var words = ""
    @State private var isTyping = true

    var body: some View {
        Panel {
            VStack(alignment: .leading, spacing: Space.small) {
                Text(say("메모")).type(.row, .semibold).foregroundStyle(Tone.strong)
                Editor($words, say("이 스레드에서 기억할 것"), lines: 3...8, step: .row, focus: $isTyping)
                Hint(say("다음 일을 할 때 같이 읽어요. 비우면 지워요."))
                GlassButton(say("남기기"), nil, .main, size: .small) {
                    save(String(words.trimmingCharacters(in: .whitespacesAndNewlines).prefix(500)))
                    close()
                }
                .frame(maxWidth: .infinity, alignment: .trailing)
            }
            .padding(8)
        }
        .onAppear { words = old }
    }
}

/// 언제 다시 볼지. 자주 고르는 때와 날짜 고르기.
private struct LaterPage: View {
    let close: () -> Void
    let pick: (Date) -> Void
    @State private var times = LaterMenu.Later.times()
    @State private var isPicking = false
    @State private var day = Calendar.current.date(byAdding: .day, value: 1, to: .now) ?? .now

    var body: some View {
        Panel {
            ForEach(times, id: \.at) { time in PanelRow(time.name, note: Moment.time(time.at)) { choose(time.at) } }
            PanelLine()
            PanelRow(say("날짜 고르기"), chosen: isPicking) { withAnimation(Move.small) { isPicking.toggle() } }
            if isPicking {
                VStack(spacing: Space.small) {
                    DatePicker(say("날짜 고르기"), selection: $day, in: Date.now..., displayedComponents: [.date, .hourAndMinute]).labelsHidden().datePickerStyle(.compact)
                    GlassButton(say("이때 다시 보기"), nil, .main, size: .small, wide: true) { choose(day) }
                }
                .padding(10)
            }
        }
    }

    private func choose(_ date: Date) {
        pick(date)
        close()
    }
}

/// 밖으로 꺼내기.
private struct ExportPage: View {
    let chat: OpenChat
    let plop: Plop
    let close: () -> Void
    let save: () -> Void

    var body: some View {
        Panel {
            PanelRow(say("글 파일로"), .file, sub: say("나눈 말과 결과를 한 파일에")) {
                close()
                save()
            }
            PanelRow(say("글로 복사"), .copy) {
                close()
                BubbleHand.copy(chat.script, plop)
            }
            if let job = chat.lastJob {
                PanelRow(say("결과 링크 복사"), .link, sub: say("7일 동안 누구나 볼 수 있어요")) {
                    close()
                    Task { if let url = await plop.link(job: job) { BubbleHand.copy(url.absoluteString, plop) } }
                }
            }
        }
    }
}
