import PlopData
import PlopDesign
import PlopStore
import SwiftUI

/// 지운 것과 되살리기. 프로젝트, 스레드, 메모, 내 기능이 함께 있다.
public struct TrashView: View {
    @Environment(Plop.self) private var plop
    @State private var isAsking = false

    public init() {}

    public var body: some View {
        let isEmpty = plop.threads.trash.value?.rows.isEmpty == true
        SettingsFrame(.trash) {
            SettingPage(say("최근 삭제된 항목"), lead: isEmpty ? say("최근 삭제된 항목이 없어요.") : nil) {
                GearLoaded(plop.threads.trash) { trash in
                    #if os(macOS)
                    if !trash.rows.isEmpty { TrashGroup(title: nil, rows: trash.rows) }
                    #else
                    ForEach(TrashPile.all(trash.rows)) { TrashGroup(title: $0.title, rows: $0.rows) }
                    SettingHint(say("삭제한 스레드와 프로젝트, 메모, 내 기능은 30일 뒤 사라져요.")).padding(.top, 2)
                    #endif
                    if !trash.rows.isEmpty {
                        SettingFold {
                            SettingGroup {
                                Row(say("모두 비우기"), action: { isAsking = true })
                                    .confirm($isAsking, say("모두 비우면 되돌릴 수 없어요"), yes: say("비우기")) { plop.emptyTrash() }
                            }
                        }
                    }
                }
            }
        }
    }
}

#if os(iOS)
/// 같은 종류끼리 모은 것.
private struct TrashPile: Identifiable {
    let kind: Trash.Kind
    let rows: [Trash.Row]
    var id: Trash.Kind { kind }

    static func all(_ rows: [Trash.Row]) -> [TrashPile] {
        [Trash.Kind.project, .thread, .memo, .addon].compactMap { kind in
            let mine = rows.filter { $0.kind == kind }
            return mine.isEmpty ? nil : TrashPile(kind: kind, rows: mine)
        }
    }

    var title: String {
        switch kind {
        case .project: say("프로젝트")
        case .thread: say("스레드")
        case .memo: say("메모")
        case .addon: say("내 기능")
        }
    }
}
#endif

private struct TrashGroup: View {
    let title: String?
    let rows: [Trash.Row]
    /// 처음에 보이는 수. 몇백 개를 한꺼번에 그리면 화면이 늦게 뜬다.
    @State private var shown = 30

    var body: some View {
        SettingGroup(title, icons: true) {
            ForEach(rows.prefix(shown)) { TrashLine(row: $0) }
            if rows.count > shown {
                Row(say("\(rows.count - shown)개 더 보기"), action: { shown += 60 })
            }
        }
    }
}

/// 누르면 그 자리에서 되돌릴지 묻는다. Mac 은 줄마다 단추가 있다. 완전히 지우기는 밀거나 길게 눌러서 연다.
private struct TrashLine: View {
    let row: Trash.Row
    @Environment(Plop.self) private var plop
    @State private var isAsking = false
    @State private var isErasing = false

    var body: some View {
        face
            .heldMenu { [[MenuItem(back, .undo, action: restore)], [MenuItem(say("완전히 지우기"), .trash, isDanger: true) { isErasing = true }]] }
            .alert(say("‘\(name)’ 완전히 지울까요?"), isPresented: $isErasing) {
                Button(say("취소"), role: .cancel) {}
                Button(say("완전히 지우기"), role: .destructive) { plop.erase(row) }
            } message: {
                Text(say("되살릴 수 없어요."))
            }
    }

    @ViewBuilder private var face: some View {
        #if os(macOS)
        Row(row.title, sub: line) { EmptyView() } tail: { GlassButton(say("되살리기"), size: .small) { plop.restore(row) } }
            .help(say("30일 동안 여기 있다가 사라져요."))
        #else
        Row(row.title, sub: line, action: { isAsking = true }) { sign } tail: { EmptyView() }
            .confirm($isAsking, isOwn ? say("‘\(name)’ 되살릴까요?") : say("‘\(name)’ 복구할까요?"), yes: back, accept: restore)
            .slides(row.title, inset: 0) {
                guard !isAsking else { return [] }
                return [SlideAct(back, .undo) { isAsking = true }] + (isOwn ? [SlideAct(say("완전히 지우기"), .trash, isDanger: true) { isErasing = true }] : [])
            }
        #endif
    }

    private func restore() { plop.restore(row) }
    private var back: String { isOwn ? say("되살리기") : say("복구") }
    /// 물음에 적는 짧은 이름.
    private var name: String { row.title.count > 14 ? row.title.prefix(14) + "…" : row.title }

    private var isOwn: Bool { row.kind == .memo || row.kind == .addon }

    @ViewBuilder private var sign: some View {
        switch row.kind {
        case .project: ProjectMark(row.title).foregroundStyle(Tone.muted).frame(width: PlopDesign.Mark.slot)
        case .thread: RowIcon(.reply)
        case .memo: RowIcon(.memo)
        case .addon: RowIcon(.puzzle)
        }
    }

    private var line: String {
        let left = row.daysLeft == 0 ? say("오늘 사라져요") : say("\(row.daysLeft)일 남음")
        return [place, left].compactMap(\.self).joined(separator: " · ")
    }

    /// 어디에 있던 것인지. Mac 은 묶음의 이름이 없어 종류를 적는다.
    private var place: String? {
        switch row.kind {
        case .project: Taste.isMac ? say("프로젝트") : row.note
        case .thread: row.note ?? say("그 밖의 일")
        case .memo: Taste.isMac ? say("메모") : row.note
        case .addon: Taste.isMac ? say("내 기능") : row.note
        }
    }
}

nonisolated extension SettingItem {
    static var trash: [SettingItem] {
        [
            SettingItem(.trash, say("최근 삭제된 항목"), say("휴지통 지운 것 되살리기 복구 비우기 완전히 삭제")),
            SettingItem(.archive, say("보관한 스레드"), say("보관함 꺼내기 복원")),
        ]
    }
}
