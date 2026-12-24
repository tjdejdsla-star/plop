import PlopData
import PlopDesign
import PlopStore
import PlopText
import SwiftUI

/// 그 일이 바꾼 것. 파일마다 쉬운 말 한 줄이 먼저 보이고, 누르면 코드가 펼쳐진다. 줄을 누르면 메모를 붙인다.
/// 코드 화면만 `Changes` 가 그리고, 그 사이에 끼는 것(메모, 되돌리기)은 여기서 준다.
public struct ChangesView: View {
    private let job: Int
    @Environment(Plop.self) private var plop
    @Environment(\.go) private var go
    @AppStorage("review.single") private var single = false
    @State private var closed: Set<Int>?
    @State private var patch: Patch?
    @State private var isRoomy = false

    public init(job: Int) { self.job = job }

    #if os(macOS)
    @Environment(\.leafFoot) private var leafFoot
    #endif

    public var body: some View {
        #if os(macOS)
        if leafFoot == nil { whole } else { ChangesDesk(job: job) }
        #else
        whole
        #endif
    }

    private var whole: some View {
        let changes = plop.work.changes(job: job), page = plop.work.page(job: job)
        return Leaf(say("바뀐 것"), .side, kicker: page.value?.job.title, width: .infinity) {
            Loaded(changes) { now in
                if now.isBare {
                    Blank(say("바뀐 파일이 없어요"), .text, sub: say("이 일은 파일을 바꾸지 않았어요"))
                } else if let patch {
                    ChangesPage(job: job, changes: now, patch: patch, single: single, closed: $closed)
                } else {
                    SkeletonRows()
                }
            }
            .frame(maxWidth: .infinity, maxHeight: .infinity)
            .bottomBar { NotesBar(job: job) }
        } tail: {
            if changes.value?.isBare == false { BarMenu(.dots, say("더 보기")) { menu() } }
        }
        .onGeometryChange(for: Bool.self) { $0.size.width >= PlopText.Changes.roomy } action: { isRoomy = $0 }
        .task(id: changes.value) { if let now = changes.value { await read(now) } }
        .watching(page)
        .watching(plop.work.notes(job: job))
        .watching(plop.work.branches(job: job))
        .task { await plop.describe(job: job) }
    }

    /// 파일 하나를 되돌리면 뒤의 파일들이 앞으로 당겨진다. 펼쳐 둔 것은 이름으로 따라간다.
    private func read(_ now: PlopData.Changes) async {
        let new = await Patch.read(now)
        if let closed, let patch {
            let open = Set(patch.files.filter { !closed.contains($0.id) }.map(\.path))
            self.closed = Set(new.files.filter { !open.contains($0.path) }.map(\.id))
        }
        patch = new
        guard closed == nil else { return }
        // 아직 보내지 않은 메모가 있는 파일은 펼쳐 둔 채로 연다
        let notes = plop.work.notes(job: job)
        await notes.settle()
        let noted = Set((notes.value ?? []).filter { $0.state == .open }.map(\.path))
        if closed == nil, !noted.isEmpty { closed = Set(new.files.filter { !noted.contains($0.path) }.map(\.id)) }
    }

    private func menu() -> [[MenuItem]] {
        let files = patch?.files ?? [], isOpen = closed.map { $0.count < files.count } ?? false
        let hasPull = plop.work.page(job: job).value?.finish?.lines.contains { $0.id.hasPrefix("pr") } ?? false
        var look = [MenuItem(isOpen ? say("모두 접기") : say("모두 펼치기"), isOpen ? .close : .widen) { closed = isOpen ? Set(files.map(\.id)) : [] }]
        // 좁은 자리에서는 늘 한 줄이다
        if isRoomy { look.append(MenuItem(say("한 줄로 보기"), chosen: single) { single.toggle() }) }
        look.append(MenuItem(say("쉬운 말로 다시 설명"), .retry) { Task { await plop.describe(job: job, again: true) } })
        return [
            files.isEmpty ? [] : look,
            [MenuItem(hasPull ? say("PR 보기") : say("PR 만들기"), .link) { go(.pull(job)) }, MenuItem(say("가지와 기록"), .history) { go(.branch(job)) }],
        ]
    }
}

private extension PlopData.Changes {
    /// 바꾼 것도 되돌려 둔 것도 없다.
    var isBare: Bool { files.isEmpty && taken.isEmpty }
}

private struct ChangesPage: View {
    let job: Int
    let changes: PlopData.Changes
    let patch: Patch
    let single: Bool
    @Binding var closed: Set<Int>?
    @Environment(Plop.self) private var plop
    @Environment(\.photos) private var photos

    var body: some View {
        PlopText.Changes(patch, style: single ? .single : .fitting, slots: slots, picture: { [photos, plop, job] file, side in
            guard let media = await plop.picture(job: job, site: file.site, path: file.path, isBefore: side == .before) else { return nil }
            return await photos.image(media.path, pixels: 1200)
        })
    }

    private var slots: PlopText.Changes.Slots {
        let notes = plop.work.notes(job: job).value ?? []
        // 따로 난 자리에서 한 일만 되돌릴 수 있다. 그 밖의 폴더는 앞의 모습이 남아 있지 않다
        let canUndo = !(plop.work.branches(job: job).value ?? []).isEmpty
        var slots = PlopText.Changes.Slots()
        slots.startsClosed = true
        slots.closed = $closed
        slots.top = AnyView(ChangesTop(job: job, changes: changes))
        if !changes.taken.isEmpty { slots.bottom = AnyView(TakenList(job: job, taken: changes.taken)) }
        slots.file = { file in AnyView(FileTools(job: job, file: file, canUndo: canUndo)) }
        if canUndo { slots.hunk = { file, hunk in AnyView(HunkTool(job: job, file: file, hunk: hunk)) } }
        slots.line = { file, line in
            let here = notes.filter { $0.sits(on: line, in: file) }
            return here.isEmpty ? nil : AnyView(VStack(spacing: 0) { ForEach(here) { NoteRow(job: job, note: $0) } })
        }
        slots.compose = { choice, close in AnyView(NoteEditor(job: job, choice: choice, close: close)) }
        return slots
    }
}

// MARK: - 위

/// 몇 개가 바뀌었고, 무엇이 달라졌고, 원본에 들어갔는지. 코드를 보기 앞에 이것만 읽어도 된다.
private struct ChangesTop: View {
    let job: Int
    let changes: PlopData.Changes
    @Environment(Plop.self) private var plop

    var body: some View {
        VStack(alignment: .leading, spacing: Space.medium) {
            VStack(alignment: .leading, spacing: 4) {
                Text(count).type(.head).foregroundStyle(Tone.strong).accessibilityAddTraits(.isHeader)
                if let line = changes.line { Text(line).type(.row).foregroundStyle(Tone.muted).textSelection(.enabled) }
            }
            if changes.files.isEmpty { Hint(say("바꾼 것을 모두 되돌려 두었어요")) }
            ForEach(lines) { line in
                LineRow(line: line, job: job, thread: plop.work.page(job: job).value?.thread)
            }
            if changes.isCut { Hint(say("너무 길어서 뒤쪽은 보이지 않아요"), .info) }
        }
        .frame(maxWidth: Extent.reading, alignment: .leading)
        .frame(maxWidth: .infinity, alignment: .leading)
        .padding(.horizontal, Space.side)
        .padding(.top, Space.small)
        .padding(.bottom, Space.large)
    }

    private var lines: [Finish.Line] { plop.work.page(job: job).value?.finish?.lines.filter { !$0.id.hasPrefix("missed") } ?? [] }

    private var count: String {
        let files = changes.files, added = files.reduce(0) { $0 + $1.added }, removed = files.reduce(0) { $0 + $1.removed }
        guard !files.isEmpty else { return say("바뀐 파일이 없어요") }
        let seen = Looked.shared.count(job: job, of: files.map(\.id))
        let whole = say("파일 \(files.count)개 · +\(added) −\(removed)")
        return seen > 0 ? whole + " · " + say("\(seen)개 확인함") : whole
    }
}

/// 되돌려 둔 것. 다시 넣을 수 있다.
private struct TakenList: View {
    let job: Int
    let taken: [Taken]
    @Environment(Plop.self) private var plop

    var body: some View {
        VStack(alignment: .leading, spacing: 0) {
            SectionHead(say("되돌려 둔 것"), count: taken.count)
            Rows {
                ForEach(taken) { one in
                    Row(one.name, sub: one.spot.map { say("\($0.new)번째 줄 둘레만") } ?? say("파일 전부")) {
                        EmptyView()
                    } tail: {
                        WordButton(say("다시 넣기"), step: .sub) { plop.putBack(job: job, one) }
                    }
                }
            }
        }
        .frame(maxWidth: Extent.reading)
        .frame(maxWidth: .infinity, alignment: .leading)
        .padding(.horizontal, Space.side)
        .padding(.top, Space.wide)
    }
}

// MARK: - 파일과 덩이의 손

/// 파일 이름 줄 끝의 "…". 다 본 파일이면 표시도 여기에 있다.
struct FileTools: View {
    let job: Int
    let file: Patch.File
    let canUndo: Bool
    @Environment(Plop.self) private var plop

    private var id: String { "\(file.site ?? ""):\(file.path)" }

    var body: some View {
        let looked = Looked.shared.has(id, job: job)
        HStack(spacing: 0) {
            if looked { Glyph(.check, 11, .semibold).foregroundStyle(Tone.faint).accessibilityLabel(say("확인함")) }
            Menu { MenuLines(groups(looked)) } label: { dots }
                .menuStyle(.button)
                .buttonStyle(.plain)
                .menuIndicator(.hidden)
                .fixedSize()
                .accessibilityLabel(say("\(file.name) 더 보기"))
        }
    }

    private var dots: some View { Glyph(.dots, 13).foregroundStyle(Tone.muted).frame(width: 28, height: Extent.touch).contentShape(Rectangle()) }

    private func groups(_ looked: Bool) -> [[MenuItem]] {
        [
            [MenuItem(say("확인함"), chosen: looked) { Looked.shared.set(id, job: job, !looked) }],
            canUndo ? [MenuItem(say("이 파일만 되돌리기"), .undo) { plop.undo(job: job, file: file.path) }] : [],
            [MenuItem(say("파일 이름 복사"), .copy) { BubbleHand.copy(file.path, plop) }],
        ]
    }
}

private struct HunkTool: View {
    let job: Int
    let file: Patch.File
    let hunk: Patch.Hunk
    @Environment(Plop.self) private var plop

    var body: some View {
        WordButton(say("이 부분만 되돌리기"), step: .sub) {
            if Press.take() { plop.undo(job: job, file: file.path, spot: .init(old: hunk.old, new: hunk.new)) }
        }
        .fixedSize()
    }
}
