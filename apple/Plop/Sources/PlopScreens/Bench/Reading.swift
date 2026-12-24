import PlopData
import PlopDesign
import PlopStore
import SwiftUI

// 아이폰과 아이패드에서 글자를 손쉬운 사용의 크기까지 키웠을 때의 작업실.
// 시스템의 글씨 단계를 끝까지 따르고, 이름은 자르지 않고 아래로 흐른다.

extension View {
    /// 보통 때는 정해 둔 크기, 손쉬운 사용의 크기에서는 시스템의 글씨 단계.
    func reading(_ size: CGFloat, _ style: Font.TextStyle, _ weight: Font.Weight = .regular) -> some View {
        modifier(ReadingType(size: size, style: style, weight: weight))
    }
}

private struct ReadingType: ViewModifier {
    let size: CGFloat
    let style: Font.TextStyle
    let weight: Font.Weight
    @Environment(\.dynamicTypeSize) private var textSize

    func body(content: Content) -> some View {
        if !Taste.isMac, textSize.isAccessibilitySize { content.font(.system(style, weight: weight)) } else { content.type(size, weight) }
    }
}

#if os(iOS)
/// 위 칸 대신 놓이는 한 줄. 큰 글자로는 칸 셋이 나란히 들어가지 않아 거르개를 모두 메뉴에 담는다.
struct ReadingTabs: View {
    let board: Board

    var body: some View {
        Menu {
            MenuLines([
                Bench.Filter.allCases.map { filter in
                    MenuItem("\(filter.name)  \(count(filter))", chosen: board.filter == filter) { board.filter = filter }
                }
            ])
        } label: {
            HStack(spacing: 10) {
                Text(board.filter.name)
                Text("\(count(board.filter))").monospacedDigit().foregroundStyle(Tone.muted)
                Image(systemName: Icon.down.rawValue).font(.system(size: 16, weight: .medium))
            }
            .font(.system(.caption, weight: .medium))
            .foregroundStyle(Tone.strong)
            .frame(minHeight: 50)
            .padding(.vertical, 5)
            .contentShape(Rectangle())
        }
        .accessibilityHint(say("작업실 필터 선택"))
        .frame(maxWidth: .infinity, alignment: .leading)
        .padding(.horizontal, Space.medium)
        .padding(.top, 8)
    }

    private func count(_ filter: Bench.Filter) -> Int { board.tally[filter] ?? 0 }
}

/// 묶음의 이름. 접지 않으므로 누르는 것이 아니다.
struct ReadingHead: View {
    let name: String

    var body: some View {
        Text(name).tracking(0.25).type(12, .semibold).foregroundStyle(Tone.faint)
            .frame(maxWidth: .infinity, minHeight: 18, alignment: .leading)
            .padding(.horizontal, Space.medium)
            .padding(.top, 28)
            .padding(.bottom, 10)
            .accessibilityAddTraits(.isHeader)
    }
}

/// 스레드 하나: 이름, 상태의 말, 요약, 프로젝트를 한 줄에 하나씩. 길게 누르지 않아도 메뉴를 열 수 있게 "…"이 늘 있다.
struct ReadingRow: View {
    let row: Bench
    let hand: Hand
    let isTwin: Bool
    @Environment(Plop.self) private var plop
    @Environment(\.go) private var go
    @Environment(\.here) private var here
    @Environment(\.apart) private var apart

    var body: some View {
        VStack(spacing: 0) {
            HStack(alignment: .top, spacing: 0) {
                if let picked = hand.picked { PickMark(on: picked.contains(row.id)).padding(.top, 18) }
                Button(action: press) { words }
                    .accessibilityValue([row.phase == .done ? nil : row.phase.name, row.isPinned ? say("고정됨") : nil].compactMap(\.self).joined(separator: ", "))
                    .accessibilityAddTraits(isChosen ? .isSelected : [])
                if hand.picked == nil { more }
            }
            .buttonStyle(.plain)
            .background { RoundedRectangle(cornerRadius: 10, style: .continuous).fill(isChosen ? Tone.chosen : .clear) }
            .liftedRow()
            .threadMenu(row, hand, picks: true)
            .slides(row.title, inset: 11) { hand.picked == nil ? menu.slides : [] }
            // 목록이 이미 양옆을 8 비워 둔다
            .padding(.horizontal, 3)
            .padding(.vertical, 4)
            Divider().padding(.horizontal, Space.medium)
        }
    }

    private var isChosen: Bool { hand.picked?.contains(row.id) ?? (here?.thread == row.id) }
    private var menu: ThreadMenu { ThreadMenu(row: row, plop: plop, hand: hand, apart: apart, picks: true) }

    private func press() { if hand.picked == nil { go(.thread(row.id)) } else { hand.toggle(row.id) } }

    private var words: some View {
        VStack(alignment: .leading, spacing: 12) {
            HStack(alignment: .firstTextBaseline, spacing: 6) {
                Text(row.title).font(.system(.body, weight: .semibold)).tracking(-0.16).lineSpacing(3).foregroundStyle(Tone.strong)
                    .multilineTextAlignment(.leading)
                    .fixedSize(horizontal: false, vertical: true)
                if row.isPinned {
                    Image(systemName: Icon.pinned.rawValue).font(.system(size: 18)).foregroundStyle(Tone.faint).accessibilityLabel(say("고정됨"))
                }
            }
            DraftSign(row: row)
            if let line = row.line { Text(line).font(.system(.footnote)).lineSpacing(2).foregroundStyle(Tone.muted).lineLimit(2) }
            place
        }
        .frame(maxWidth: .infinity, alignment: .leading)
        .padding(.leading, 9)
        .padding(.trailing, row.phase == .done ? 4 : 28)
        .padding(.vertical, 11)
        .contentShape(Rectangle())
        .overlay(alignment: .trailing) { PhaseSign(phase: row.phase).accessibilityHidden(true) }
    }

    /// 이름이 같은 스레드가 또 있으면 번호, 그리고 프로젝트. 프로젝트가 없으면 맡은 AI.
    @ViewBuilder private var place: some View {
        let name = row.project ?? row.maker
        if isTwin || name != nil {
            VStack(alignment: .leading, spacing: 5) {
                if isTwin { Text(verbatim: "#\(row.id)").monospacedDigit() }
                if let name { Text(name).lineLimit(2) }
            }
            .font(.system(.caption))
            .foregroundStyle(Tone.muted)
        }
    }

    private var more: some View {
        Menu { MenuLines(menu.groups) } label: {
            Image(systemName: Icon.dots.rawValue).font(.system(size: 21, weight: .medium)).foregroundStyle(Tone.muted)
                .frame(width: Extent.touch, height: Extent.touch)
                .contentShape(Rectangle())
        }
        .accessibilityLabel(say("\(row.title) 메뉴"))
    }
}
#endif
