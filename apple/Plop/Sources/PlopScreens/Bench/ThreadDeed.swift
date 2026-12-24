import PlopData
import PlopDesign
import PlopStore
import SwiftUI

/// 스레드의 메뉴에서 고른 뒤에 한 번 더 적거나 묻는 창.
/// 줄마다 늘 달아 두면 목록이 무겁다. 고른 줄에만 붙였다가 닫히면 뗀다.
///
///     .background { if let deed { ThreadDeed(kind: deed, thread: id, title: title, job: job) { deed = nil } } }
struct ThreadDeed: View {
    enum Kind: Hashable {
        case rename, note, delete, later, export
        /// 묻지 않고 넓게 하는 단계를 켤 때.
        case level(Level)
        /// 메모 줄이 쓰는 것. 스레드는 메뉴 안에서 고른다.
        case move
    }

    let kind: Kind
    let thread: Int
    let title: String
    /// 이 스레드의 마지막 일. 하는 중이면 지울 때 함께 멈춘다고 알린다.
    var job: Int?
    /// 지운 스레드의 화면에서 나가는 손.
    var gone: () -> Void = {}
    let close: () -> Void
    @State private var isOpen = false
    @State private var text = ""
    @Environment(Plop.self) private var plop

    /// 메모에 담을 수 있는 글자 수.
    private static let longest = 500

    var body: some View {
        Color.clear
            .modifier(Asking(deed: self, isOpen: $isOpen, text: $text))
            .task {
                switch kind {
                case .rename: text = title
                case .note:
                    let chat = plop.threads.open(thread)
                    if chat.chat?.note == nil { await chat.know() }
                    text = chat.chat?.note ?? ""
                default: break
                }
                isOpen = true
            }
            .onChange(of: isOpen) { if !isOpen { close() } }
            .accessibilityHidden(true)
    }

    fileprivate func note(_ text: String) {
        let text = String(text.trimmingCharacters(in: .whitespacesAndNewlines).prefix(Self.longest))
        plop.note(thread: thread, text)
        plop.remark(text.isEmpty ? say("메모를 지웠어요") : say("메모를 남겼어요"))
    }

    fileprivate func turn(on level: Level) {
        Task {
            if level == .full, await !Owner.confirm(say("이 스레드에 파일 수정·실행·설치 허용")) { return plop.remark(say("인증 취소")) }
            plop.keep(level: level, thread: thread)
        }
    }
}

private struct Asking: ViewModifier {
    let deed: ThreadDeed
    @Binding var isOpen: Bool
    @Binding var text: String
    @Environment(Plop.self) private var plop

    func body(content: Content) -> some View {
        switch deed.kind {
        case .rename:
            content.alert(say("이름 바꾸기"), isPresented: $isOpen) {
                TextField(say("이름"), text: $text)
                Button(say("바꾸기")) { plop.rename(thread: deed.thread, text) }
                cancel
            }
        case .note:
            content.alert(say("메모"), isPresented: $isOpen) {
                TextField(say("이 스레드에 남길 한 줄"), text: $text)
                Button(say("남기기")) { deed.note(text) }
                cancel
            } message: {
                Text(say("plop 이 이 스레드의 다음 일에 같이 읽어요. 비우면 지워요."))
            }
        case .delete:
            let isBusy = plop.isAtWork(deed.job)
            content.alert(say("이 스레드를 삭제할까요?"), isPresented: $isOpen) {
                cancel
                Button(isBusy ? say("멈추고 삭제") : say("삭제"), role: .destructive) {
                    plop.delete(threads: [deed.thread])
                    deed.gone()
                }
            } message: {
                Text((isBusy ? say("하는 중인 일도 멈춰요.") + " " : "") + say("최근 삭제된 항목에서 30일 동안 복구할 수 있어요."))
            }
        case .level(let level):
            content.alert(say("\(level.name) 를 켤까요?"), isPresented: $isOpen) {
                cancel
                Button(say("켜기")) { deed.turn(on: level) }
            } message: {
                Text(level.about)
            }
        case .later: content.modifier(DayWindow(isOpen: $isOpen) { plop.later(thread: deed.thread, until: $0) })
        case .export:
            let name = "\(plop.threads.open(deed.thread).chat?.title ?? "plop").md"
            content.fileExporter(isPresented: $isOpen, document: TalkFile(plop.threads.open(deed.thread).script), contentType: .plainText, defaultFilename: name) {
                if case .success = $0 { plop.remark(say("파일로 내보냈어요")) }
            }
        case .move: content
        }
    }

    private var cancel: some View { Button(say("취소"), role: .cancel) {} }
}

/// 날짜와 시각을 고르는 창. Mac 은 누른 자리에 붙고, 아이폰은 아래에서 올라온다.
struct DayWindow: ViewModifier {
    @Binding var isOpen: Bool
    let choose: (Date) -> Void
    @State private var day = Calendar.current.date(byAdding: .day, value: 1, to: .now) ?? .now

    func body(content: Content) -> some View {
        #if os(macOS)
        content.popover(isPresented: $isOpen, arrowEdge: .bottom) { picker.padding(16).frame(width: 300) }
        #else
        content.sheet(isPresented: $isOpen) {
            picker.padding(20).presentationDetents([.height(520)]).presentationDragIndicator(.visible).presentationBackground(Tone.page)
        }
        #endif
    }

    private var picker: some View {
        VStack(spacing: 14) {
            DatePicker(say("날짜 고르기"), selection: $day, in: Date.now..., displayedComponents: [.date, .hourAndMinute])
                .datePickerStyle(.graphical)
                .labelsHidden()
                .tint(Tone.strong)
            GlassButton(say("이때 다시 보기"), nil, .main, size: .mid, wide: true) {
                isOpen = false
                choose(day)
            }
        }
    }
}
