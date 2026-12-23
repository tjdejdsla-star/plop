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
        SettingsFrame(.trash) {
            SettingPage(say("최근 삭제된 항목")) {
                GearLoaded(plop.threads.trash) { trash in
                    if trash.rows.isEmpty {
                        Blank(say("지운 것이 없어요"), .trash, sub: say("지운 것은 30일 동안 여기 남아 있어요."))
                    } else {
                        empty(trash.rows.count)
                        ForEach(TrashPile.all(trash.rows)) { TrashGroup(pile: $0) }
                    }
                }
            }
        }
    }

    private func empty(_ count: Int) -> some View {
        SettingGroup {
            LongRow(say("30일이 지나면 저절로 사라져요"), say("\(count)개가 있어요")) {
                GlassButton(say("모두 비우기"), size: .small) { isAsking = true }
            }
            .confirm($isAsking, say("모두 비우면 되돌릴 수 없어요"), yes: say("비우기")) { plop.emptyTrash() }
        }
    }
}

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

private struct TrashGroup: View {
    let pile: TrashPile
    /// 처음에 보이는 수. 몇백 개를 한꺼번에 그리면 화면이 늦게 뜬다.
    @State private var shown = 30

    var body: some View {
        SettingGroup(pile.title) {
            ForEach(pile.rows.prefix(shown)) { TrashLine(row: $0) }
            if pile.rows.count > shown {
                Row(say("\(pile.rows.count - shown)개 더 보기"), action: { shown += 60 })
            }
        }
    }
}

private struct TrashLine: View {
    let row: Trash.Row
    @Environment(Plop.self) private var plop

    var body: some View {
        LongRow(row.title, line) {
            HStack(spacing: Space.tight) {
                GlassButton(say("되살리기"), size: .small) { plop.restore(row) }.accessibilityLabel(say("\(row.title) 되살리기"))
                RowMenu(say("\(row.title) 더 보기")) {
                    [[MenuItem(say("완전히 지우기"), .trash, again: say("되돌릴 수 없어요")) { plop.erase(row) }]]
                }
            }
        }
    }

    private var line: String {
        let left = row.daysLeft == 0 ? say("오늘 사라져요") : say("\(row.daysLeft)일 뒤 사라져요")
        return row.note.map { "\($0) · \(left)" } ?? left
    }
}

nonisolated extension SettingItem {
    static var trash: [SettingItem] {
        [SettingItem(.trash, say("최근 삭제된 항목"), say("휴지통 지운 것 되살리기 복구 비우기 완전히 삭제"))]
    }
}
