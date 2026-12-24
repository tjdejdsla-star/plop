import PlopData
import PlopDesign
import PlopScreens
import PlopStore
import SwiftUI

/// 오른쪽 살펴보기 칸: 결과 미리보기, 바뀐 것, 작업 폴더, 터미널. 그 위에 연 것이 있으면 그것을 보인다.
struct AsidePane: View {
    @AppStorage(Taste.Key.manner) private var manner = Taste.Manner.detail
    let studio: Studio
    let width: CGFloat
    /// 창으로 떠 있나. 닫는 단추는 창의 머리에 있다.
    var isAlone = false
    /// 다시 불러오려고 새로 짓는 번호.
    @State private var round = 0
    @State private var telling = Telling(isBeside: true)
    @Environment(Plop.self) private var plop
    @Environment(\.go) private var go

    var body: some View {
        let thread = studio.subject(plop), look = studio.aside.look(thread)
        let job = thread.flatMap { Seen(plop.threads.open($0), look.job).job }
        let told = AsideTold(plop: plop, thread: thread, job: job, files: telling.files, room: studio.room) { press($0, thread) }
        let isBeside = telling.isBeside && Telling.fits(width, seenPart(look)) && told.isWorth
        VStack(spacing: 0) {
            if let thread { tabs(thread, look, isBeside) }
            if let top = look.stack.last {
                PlaceView(top).id(top)
                    .environment(\.leave, Leave { back(thread, look) })
            } else if let thread {
                let seen = Seen(plop.threads.open(thread), look.job)
                picker(thread, look, seen)
                AsidePart(part: look.part, thread: line(thread, seen.job)?.id ?? thread, seen: seen, terminal: look.terminal)
                    .id("\(look.part.rawValue)/\(seen.job ?? 0)/\(round)")
                    .environment(\.leave, nil)
                    .environment(\.leafFoot, foot(look.part, seen))
                    .beside(told, isBeside, width: width)
            } else if plop.threads.bench.value != nil {
                // 아직 스레드가 없는 프로젝트
                AsideTabs(part: .preview, parts: [.preview], job: nil, width: width) { _ in } tail: { close }
                AsidePart(part: .preview, thread: nil, seen: Seen(job: nil, show: nil), terminal: nil)
            }
        }
        .environment(\.go, Go { studio.goFromAside($0, plop) })
        .tells(told, $telling)
    }

    private func seenPart(_ look: Aside.Look) -> Aside.Part? { look.stack.isEmpty ? look.part : nil }

    private func press(_ press: AsideTold.Press, _ thread: Int?) {
        telling.isOpen = false
        switch press {
        case .changes: if let thread { studio.aside.pick(.changes, thread) }
        case .row(let row): if let room = studio.room { studio.aside.pick(row.id, in: room) } else if let thread { studio.aside.hold(row.job, thread) }
        case .job(let job): studio.goFromAside(.job(job), plop)
        }
    }

    /// 스레드 옆이면 하나 앞으로, 아니면 다 돌아왔을 때 닫는다.
    private func back(_ thread: Int?, _ look: Aside.Look) {
        studio.aside.back(thread)
        if thread == nil, look.stack.count < 2 { studio.aside.fold() }
    }

    // MARK: 갈래

    private func tabs(_ thread: Int, _ look: Aside.Look, _ isBeside: Bool) -> some View {
        let job = Seen(plop.threads.open(thread), look.job).job
        return AsideTabs(part: look.stack.isEmpty ? look.part : nil, job: job, width: width) { studio.aside.pick($0, thread) } tail: {
            TellButton(telling: $telling, fits: Telling.fits(width, seenPart(look)), isShown: isBeside)
            close
        }
    }

    @ViewBuilder private var close: some View { if !isAlone { DeskButton(.close, say("검토 창 닫기"), size: 12, keys: Deed.aside.sign) { studio.flipAside() } } }

    // MARK: 무엇을 보나

    private func picker(_ thread: Int, _ look: Aside.Look, _ seen: Seen) -> some View {
        HStack(spacing: 6) {
            DeskMenu(say("검토할 결과 선택")) { choices(thread, seen) } face: {
                HStack(spacing: 7) {
                    ThreadDot(ai: seen.ai ?? line(thread, seen.job)?.worker?.ai)
                    Text(line(thread, seen.job)?.title ?? plop.threads.open(thread).chat?.title ?? "").type(13, .medium).lineLimit(1)
                    Glyph(.down, 9)
                }
                .foregroundStyle(Tone.text)
                .padding(.horizontal, 5)
                .frame(height: 29)
            }
            .frame(maxWidth: max(145, width * 0.45), alignment: .leading)
            .fixedSize(horizontal: false, vertical: true)
            Spacer(minLength: 0)
            if width > 485, let name = seen.name { Text(name).type(12).foregroundStyle(Tone.faint).lineLimit(1).truncationMode(.middle) }
            DeskButton(.retry, say("다시 불러오기"), size: 12, side: 25) { reload(seen.job) }.disabled(seen.job == nil)
            if manner == .detail || look.job != nil {
                DeskButton(.pin, look.job == nil ? say("이 결과 고정") : say("고정 해제"), chosen: look.job != nil, size: 12, side: 25) {
                    studio.aside.hold(look.job == nil ? seen.job : nil, thread)
                }
                .disabled(seen.job == nil)
            }
            let owner = line(thread, seen.job)?.id ?? thread
            DeskButton(.open, studio.thread != owner ? say("스레드 열기") : say("결과 자세히 보기"), size: 13, side: 25) {
                if studio.thread != owner { studio.go(.thread(owner)) } else if let job = seen.job { studio.goFromAside(.result(job), plop) }
            }
            .disabled(studio.thread == owner && seen.job == nil)
        }
        .padding(.horizontal, 12)
        .deskHead(40)
        .background(Tone.side)
    }

    private func reload(_ job: Int?) {
        round += 1
        if let job { Task { await plop.work.page(job: job).reload() } }
    }

    /// 보고 있는 결과가 난 스레드. 옆 스레드의 결과를 골라 볼 수도 있다.
    private func line(_ thread: Int, _ job: Int?) -> Bench? {
        let rows = plop.threads.bench.value ?? []
        return rows.first { job != nil && $0.job == job } ?? rows.first { $0.id == thread }
    }

    private func choices(_ thread: Int, _ seen: Seen) -> [[MenuItem]] {
        var list: [MenuItem] = []
        if let room = studio.room {
            list = (plop.threads.board.rooms[room] ?? []).filter { $0.job != nil }.map { row in
                MenuItem(row.title, chosen: row.id == thread) { studio.aside.pick(row.id, in: room) }
            }
        } else {
            list = plop.threads.open(thread).finishes.reversed().map { finish in
                MenuItem(finish.title ?? say("작업 #\(finish.job)"), chosen: finish.job == seen.job) { studio.aside.hold(finish.job, thread) }
            }
        }
        return [list, [MenuItem(say("만든 것 보기")) { studio.go(.made) }]].filter { !$0.isEmpty }
    }

    /// 미리보기에만 아래 줄이 있다. 터미널과 파일은 저마다의 줄을 가진다.
    private func foot(_ part: Aside.Part, _ seen: Seen) -> LeafFoot? {
        guard let job = seen.job, part == .preview || part == .changes else { return nil }
        return LeafFoot(say("작업 #\(job)"), say("작업 세부 내용 열기")) { studio.goFromAside(.job(job), plop) }
    }
}

/// 살펴보기의 갈래와 오른쪽의 단추. 그 위에 연 것이 있으면 아무 갈래도 고르지 않은 것이다(part 가 nil).
struct AsideTabs<Tail: View>: View {
    let part: Aside.Part?
    /// 이것만 보인다. 안 주면 보기 방식을 따른다.
    var parts: [Aside.Part]?
    let job: Int?
    let width: CGFloat
    let pick: (Aside.Part) -> Void
    @ViewBuilder let tail: Tail
    @AppStorage(Taste.Key.manner) private var manner = Taste.Manner.detail
    @Environment(Plop.self) private var plop

    /// 간단히 볼 때는 미리보기만. 다른 것을 짚어 열었으면 그것도 보인다.
    private var shown: [Aside.Part] { parts ?? (manner == .detail ? Aside.Part.allCases : [.preview] + (part.map { $0 == .preview ? [] : [$0] } ?? [])) }

    var body: some View {
        HStack(spacing: width < 455 ? 0 : 8) {
            ForEach(shown) { tab($0) }
            Spacer(minLength: 0)
            tail
        }
        .padding(.horizontal, width < 455 ? 6 : 13)
        .deskHead()
    }

    private func tab(_ one: Aside.Part) -> some View {
        let isOn = one == part
        return Button { pick(one) } label: {
            HStack(spacing: 6) {
                Text(one.title)
                if one == .changes, let files, files > 0 { Text("\(files)").type(12).foregroundStyle(Tone.faint) }
            }
            .type(width < 440 ? 12 : 13.5, isOn ? .semibold : .medium)
            .foregroundStyle(isOn ? Tone.strong : Tone.muted)
            .lineLimit(1)
            .padding(.horizontal, width < 455 ? 7 : 9)
            .frame(height: 44)
            .overlay(alignment: .bottom) { if isOn { Capsule().fill(Tone.strong).frame(height: 2).padding(.horizontal, 6) } }
            .contentShape(Rectangle())
        }
        .buttonStyle(.plain)
        .accessibilityAddTraits(isOn ? .isSelected : [])
    }

    private var files: Int? { job.flatMap { plop.work.outcome(of: $0)?.size?.files } }
}

/// 살펴보는 결과 하나.
struct Seen {
    let job: Int?
    let show: Show?
    let name: String?
    let ai: AI?

    init(_ chat: OpenChat, _ held: Int?) {
        let all = chat.finishes, finish = held.flatMap { job in all.last { $0.job == job } } ?? all.last
        job = held ?? finish?.job
        show = finish?.shows.first
        name = finish?.shows.first?.name ?? finish?.files.first?.name
        ai = finish?.worker?.ai
    }

    init(job: Int?, show: Show?) { (self.job, self.show, name, ai) = (job, show, show?.name, nil) }
}

private extension OpenChat {
    var finishes: [Finish] { items.compactMap { if case .result(let finish) = $0 { finish } else { nil } } }
}

private extension Aside.Part {
    var title: String {
        switch self {
        case .preview: say("미리보기")
        case .changes: say("변경")
        case .files: say("파일")
        case .terminal: say("터미널")
        }
    }
}

struct AsidePart: View {
    let part: Aside.Part
    let thread: Int?
    let seen: Seen
    let terminal: String?
    @Environment(\.go) private var go

    var body: some View {
        switch part {
        case .preview:
            if let show = seen.show { ShowView(show) } else if let job = seen.job { ResultView(job: job) } else { none }
        case .changes:
            if let job = seen.job { ChangesView(job: job) } else { none }
        case .files:
            if let thread { FolderView("", in: "thread:\(thread)") } else { none }
        case .terminal:
            if let terminal {
                TerminalView(terminal)
            } else if let job = seen.job {
                TerminalView(TerminalView.record(of: job))
            } else {
                none
            }
        }
    }

    private var none: some View {
        VStack(spacing: 15) {
            Glyph(.noteSide, 24, .light).foregroundStyle(Tone.muted)
            Text(say("볼 결과를 골라 주세요")).type(14, .semibold).foregroundStyle(Tone.text)
            GlassButton(say("만든 것 보기"), size: .small) { go(.made) }
        }
        .padding(24)
        .frame(maxWidth: .infinity, maxHeight: .infinity)
        .background(Tone.inset)
    }
}

