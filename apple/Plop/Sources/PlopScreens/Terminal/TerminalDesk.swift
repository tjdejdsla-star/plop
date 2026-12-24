#if os(macOS)
import PlopData
import PlopDesign
import PlopStore
import PlopText
import SwiftUI

/// Mac 의 살펴보기 칸에서 보는 터미널. 맨 앞은 맡긴 일이 남긴 글이고, 그 옆에 이 작업 폴더에서 연 셸들이 선다.
public struct TerminalDesk: View {
    private let thread: Int
    private let job: Int?
    /// 다른 데서 열어 달라고 한 터미널. 이 폴더의 것이 아니어도 탭에 선다.
    private let called: String?
    @State private var chosen: String?
    @State private var session: Term.Session?
    @State private var isBusy = false
    @Environment(Plop.self) private var plop
    @Environment(\.ask) private var ask

    public init(thread: Int, job: Int?, chosen: String?) {
        (self.thread, self.job, called) = (thread, job, chosen)
        _chosen = State(initialValue: chosen)
    }

    private var root: String { "thread:\(thread)" }
    private var shells: [Terminal] { (plop.files.terminals.value ?? []).filter { $0.place == root || $0.id == called } }

    public var body: some View {
        VStack(spacing: 0) {
            head
            if let chosen {
                ShellStage(id: chosen, exit: shells.first { $0.id == chosen }?.exit, session: $session).id(chosen)
            } else if let job {
                JobOutput(job: job)
            } else {
                TapeWords { Text(say("열린 터미널 없음")).foregroundStyle(Tone.muted) }
                TapeFoot(isReadOnly: true, exit: nil)
            }
        }
        .type(13)
        .foregroundStyle(Tone.text)
        .background(Tone.inset)
        .task { await plop.files.terminals.watch() }
        .onChange(of: called) { if let called { chosen = called } }
    }

    // MARK: 머리

    private var head: some View {
        HStack(spacing: 3) {
            ScrollView(.horizontal) {
                HStack(spacing: 4) {
                    if job != nil { tab(nil) { Text(say("작업 출력")).padding(7) } }
                    ForEach(shells) { shell in tab(shell.id) { Text(shell.title).lineLimit(1).padding(.horizontal, 9).frame(height: 27) } }
                }
                .padding(.horizontal, 8)
                .frame(height: 36)
            }
            .scrollIndicators(.hidden)
            DeskButton(.plus, say("이 위치에서 터미널 열기"), size: 12) { open() }.disabled(isBusy || plop.reach != .live)
            if let chosen, session?.id == chosen, session?.isOver == false {
                DeskButton(.close, say("터미널 닫기"), size: 12) {
                    ask(say("이 셸에서 실행 중인 작업을 종료할까요?"), yes: say("종료")) { shut(chosen) }
                }
                .disabled(isBusy || plop.reach != .live)
            }
        }
        .padding(.horizontal, 8)
        .deskHead(41)
        .background(Tone.side)
    }

    private func tab(_ id: String?, @ViewBuilder _ label: () -> some View) -> some View {
        Button { chosen = id } label: { label() }
            .buttonStyle(DeskStyle(chosen: id == chosen, ink: Tone.text))
            .accessibilityAddTraits(id == chosen ? .isSelected : [])
    }

    private func open() {
        isBusy = true
        Task {
            do throws(Fault) {
                let new = try await plop.files.openTerminal(in: root, columns: 80, rows: 24)
                await plop.files.terminals.reload()
                chosen = new.id
            } catch {
                plop.remark(error.line)
            }
            isBusy = false
        }
    }

    private func shut(_ id: String) {
        plop.files.close(id)
        chosen = nil
    }
}

/// 셸 하나. 글 위에서 바로 쳐도 되고 아래 칸에 한 줄을 다 적어 보내도 된다.
private struct ShellStage: View {
    let id: String
    let exit: Int?
    @Binding var session: Term.Session?
    @State private var command = ""
    @Environment(Plop.self) private var plop
    @Environment(\.colorScheme) private var scheme
    @Environment(\.displayScale) private var scale
    @Environment(\.openURL) private var open

    private let size: CGFloat = 12.5

    var body: some View {
        VStack(spacing: 0) {
            ZStack(alignment: .bottom) {
                if let session, session.id == id {
                    TermGlass(session: session, isDark: scheme == .dark, size: size)
                        // 글 상자가 스스로 두는 여백을 뺀 만큼
                        .padding(.horizontal, 17 - Space.medium)
                        .padding(.vertical, 17 - Space.small)
                        .opacity(session.isReady ? 1 : 0)
                    TermNotice(session: session, again: nil)
                }
            }
            .frame(maxWidth: .infinity, maxHeight: .infinity)
            if session?.isOver == true { TapeFoot(isReadOnly: false, exit: exit) } else { line }
        }
        .task {
            let new = Term.Session(id, plop.files, Term.Face(size: size, scale: scale, isDark: scheme == .dark))
            new.openURL = { open($0) }
            session = new
            await new.listen()
            // 끝난 값은 목록에 적혀 온다
            if !Task.isCancelled { await plop.files.terminals.reload() }
        }
    }

    private var line: some View {
        HStack(spacing: 6) {
            TextField(say("명령 입력"), text: $command)
                .textFieldStyle(.plain)
                .font(.system(size: 13, design: .monospaced))
                .onSubmit(send)
            DeskButton(.halt, say("실행 중단")) { session?.type("\u{3}") }
            DeskButton(.send, say("입력 보내기"), action: send)
        }
        .disabled(plop.reach != .live)
        .padding(.horizontal, 10)
        .frame(height: 44)
        .background(Tone.card)
    }

    private func send() {
        session?.type(command + "\r")
        command = ""
    }
}

/// 맡긴 일이 하면서 남긴 글. 읽기만 한다.
private struct JobOutput: View {
    let job: Int
    @State private var output = PlopText.Output()
    @State private var last: PlopData.Output?
    @State private var isOver = false
    @Environment(Plop.self) private var plop

    var body: some View {
        VStack(spacing: 0) {
            if output.isEmpty {
                TapeWords {
                    if isOver { Text(last?.isAlive == false ? say("출력 없음") : say("출력 수신 실패")).foregroundStyle(Tone.muted) }
                }
            } else {
                Log(output)
                if isOver, last?.isAlive != false { Text(say("출력 수신 실패")).foregroundStyle(Tone.muted).padding(17).frame(maxWidth: .infinity, alignment: .leading) }
            }
            TapeFoot(isReadOnly: true, exit: last?.exit)
        }
        .task {
            for await piece in plop.files.output(of: job) {
                output.add(piece.data)
                last = piece
            }
            isOver = !Task.isCancelled
        }
    }
}

/// 글이 놓이는 바탕에 적는 말.
private struct TapeWords<Words: View>: View {
    @ViewBuilder let words: Words

    var body: some View { words.padding(17).frame(maxWidth: .infinity, maxHeight: .infinity, alignment: .topLeading) }
}

private struct TapeFoot: View {
    let isReadOnly: Bool
    let exit: Int?

    var body: some View {
        HStack {
            if isReadOnly { Text(say("읽기 전용")) }
            Spacer()
            if let exit { Text(say("종료됨 · \(exit)")) }
        }
        .foregroundStyle(Tone.muted)
        .padding(12)
        .background(Tone.side)
    }
}
#endif
