import PlopData
import PlopDesign
import PlopStore
import SwiftUI

/// 넓은 아이패드에서 작업실 목록 곁에 놓이는 것.
public struct BenchAside: View {
    @Environment(Plop.self) private var plop

    public init() {}

    public var body: some View { BenchPeek(board: plop.threads.board) }
}

/// 작업실 목록 곁의 미리보기. 보기만 해서는 새 결과를 본 것으로 치지 않는다.
struct BenchPeek: View {
    let board: Board
    @Environment(\.go) private var go
    @Environment(\.apart) private var apart
    @Environment(\.accessibilityReduceMotion) private var isCalm

    var body: some View {
        let rows = board.open
        ScrollView {
            VStack(alignment: .leading, spacing: 20) {
                if let now = rows.first(where: { $0.id == board.peek }) ?? rows.first {
                    head(rows, rows.firstIndex { $0.id == now.id } ?? 0)
                    about(now)
                    if let line = now.line { Text(line).lineSpacing(5).reading(side(15, 16), .body).textSelection(.enabled) }
                    HStack(spacing: 16) {
                        GlassButton(say("대화 열기"), nil, .main) { go(.thread(now.id)) }
                            .keyboardShortcut(Taste.isMac ? .return : "o", modifiers: .command)
                            .help(say("대화 열기 (⌘↩)"))
                        if let apart { Button(say("새 창에서 열기")) { apart(.thread(now.id)) }.type(14, .medium).buttonStyle(DimStyle()) }
                    }
                } else {
                    Text(say("스레드 없음")).foregroundStyle(Tone.muted).padding(.top, 36)
                        .frame(maxWidth: .infinity, alignment: board.room == nil ? .center : .leading)
                }
                BenchRooms(board: board)
            }
            .frame(maxWidth: 680, alignment: .leading)
            .padding(.horizontal, side(32, 24))
            .padding(.vertical, side(28, 20))
            .frame(maxWidth: .infinity)
        }
        .type(side(14, 15.5))
        .foregroundStyle(Tone.text)
        .frame(maxWidth: .infinity, maxHeight: .infinity)
        .background(Tone.card)
    }

    private func head(_ rows: [Bench], _ i: Int) -> some View {
        HStack(spacing: 0) {
            Text(say("미리보기")).reading(13, .caption, .medium)
            Spacer(minLength: 6)
            if rows.count > 1 {
                Text(verbatim: "\(i + 1) / \(rows.count)").reading(12, .caption2).monospacedDigit().padding(.trailing, 8)
                    .contentTransition(.numericText(value: Double(i)))
                    .animation(isCalm ? nil : .easeOut(duration: 0.17), value: i)
                    .accessibilityLabel(say("\(rows.count)개 중 \(i + 1)번째"))
                step(rows, i - 1, .back, say("이전 미리보기"), .upArrow, "⌥↑")
                step(rows, i + 1, .next, say("다음 미리보기"), .downArrow, "⌥↓")
            }
        }
        .foregroundStyle(Tone.muted)
    }

    private func step(_ rows: [Bench], _ to: Int, _ icon: Icon, _ words: String, _ key: KeyEquivalent, _ sign: String) -> some View {
        Button { board.peek = rows[to].id } label: { Glyph(icon, side(12, 15), .medium).frame(width: side(32, 44), height: side(32, 44)).contentShape(Rectangle()) }
            .buttonStyle(DimStyle())
            .disabled(!rows.indices.contains(to))
            .keyboardShortcut(key, modifiers: .option)
            .accessibilityLabel(words)
            .help("\(words) (\(sign))")
    }

    private func about(_ row: Bench) -> some View {
        VStack(alignment: .leading, spacing: 9) {
            Text(row.title).tracking(-0.45).lineSpacing(4).reading(side(24, 26), .title2, .bold).foregroundStyle(Tone.strong)
            Text([row.phase == .done ? nil : row.phase.name, row.project, row.maker].compactMap(\.self).joined(separator: "   ·   "))
                .reading(13, .caption).foregroundStyle(Tone.muted)
        }
        .contentTransition(.opacity)
        .animation(isCalm ? nil : .easeOut(duration: 0.16), value: row.id)
    }
}

/// 프로젝트별 보기. 누르면 목록이 그 프로젝트의 것만으로 줄고, 또 누르면 풀린다.
private struct BenchRooms: View {
    let board: Board
    @Environment(\.dynamicTypeSize) private var textSize

    /// 큰 글자에서는 이름 아래에 수를 놓는다.
    private var isReading: Bool { !Taste.isMac && textSize.isAccessibilitySize }

    var body: some View {
        if !board.shares.isEmpty && board.word.isEmpty || board.room != nil {
            Tone.line.frame(height: 1)
            VStack(alignment: .leading, spacing: isReading ? 22 : 4) {
                HStack(spacing: 8) {
                    Text(say("프로젝트별 보기")).reading(side(14, 15.5), .callout, .semibold).foregroundStyle(Tone.strong)
                    Spacer(minLength: 0)
                    if board.room != nil {
                        Button(say("전체 보기")) { board.room = nil }.reading(13, .caption, .medium).foregroundStyle(Tone.muted).buttonStyle(DimStyle())
                            .accessibilityHint(say("프로젝트 필터를 해제하고 전체 작업 보기"))
                    }
                }
                .padding(.bottom, 8)
                ForEach(board.shares) { line($0) }
            }
        }
    }

    private func line(_ share: Board.Share) -> some View {
        let isOn = board.room == share.id
        return Button { board.room = isOn ? nil : share.id } label: {
            HStack(spacing: 10) {
                ProjectMark(share.id, 13).foregroundStyle(isOn ? Tone.strong : Tone.muted)
                let layout = isReading ? AnyLayout(VStackLayout(alignment: .leading, spacing: 5)) : AnyLayout(HStackLayout(spacing: 10))
                layout {
                    Text(share.id).reading(side(14, 15.5), .callout, isOn ? .semibold : .medium).foregroundStyle(Tone.strong)
                        .lineLimit(isReading ? nil : 1)
                    if !isReading { Spacer(minLength: 2) }
                    Text(share.words).monospacedDigit().fixedSize().foregroundStyle(isOn || share.mine > 0 ? Tone.strong : Tone.muted)
                }
                .frame(maxWidth: .infinity, alignment: .leading)
                Glyph(isOn ? .close : .next, 11, isOn ? .semibold : .regular).foregroundStyle(isOn ? Tone.strong : Tone.muted)
            }
            .reading(13, .caption)
            .padding(.horizontal, 8)
            .frame(minHeight: side(38, 44))
            .contentShape(Rectangle())
            .background { if isOn { RoundedRectangle(cornerRadius: 10, style: .continuous).fill(Tone.chosen) } }
        }
        .buttonStyle(DimStyle())
        .padding(.horizontal, -8)
        .accessibilityAddTraits(isOn ? .isSelected : [])
        .accessibilityHint(isOn ? say("누르면 필터 해제하고 전체 작업 보기") : say("대화 \(share.all)개 보기"))
        .help(isOn ? say("누르면 필터 해제") : say("\(share.id) 프로젝트만 보기"))
    }
}

/// 한 프로젝트만 보는 중이라는 표시. 누르면 풀린다. Mac 은 알약, 아이패드는 바탕 없는 줄.
struct BenchScope: View {
    let room: String
    let drop: () -> Void
    @Environment(\.dynamicTypeSize) private var textSize

    var body: some View {
        Button(action: drop) {
            HStack(spacing: 6) {
                ProjectMark(room, side(12, 13)).foregroundStyle(Taste.isMac ? Tone.muted : Tone.text)
                Text(room).reading(13, .caption, Taste.isMac ? .semibold : .medium).lineLimit(!Taste.isMac && textSize.isAccessibilitySize ? 2 : 1)
                Glyph(.close, side(10, 13), .semibold).foregroundStyle(Tone.muted)
            }
            .padding(.horizontal, side(10, 0))
            .padding(.vertical, 5)
            .background(Taste.isMac ? Tone.well : .clear, in: Capsule())
            .frame(minHeight: side(32, 44))
            .contentShape(Rectangle())
        }
        .buttonStyle(DimStyle())
        .help(say("프로젝트 필터 해제"))
        .accessibilityLabel(say("\(room) 필터 해제"))
        .padding(.horizontal, side(16, Space.medium))
    }
}

private func side(_ mac: CGFloat, _ pad: CGFloat) -> CGFloat { Taste.isMac ? mac : pad }

extension Bench {
    /// 맡은 모델. 모르면 AI 의 이름.
    var maker: String? { worker.map { $0.label ?? $0.ai.name } }
}

private extension Board.Share {
    var words: String { mine > 0 ? say("내 차례 \(mine)") : working > 0 ? say("하는 중 \(working)") : say("\(all)개") }
}
