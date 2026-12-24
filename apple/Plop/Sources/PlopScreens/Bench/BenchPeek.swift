#if os(macOS)
import PlopData
import PlopDesign
import PlopStore
import SwiftUI

/// 작업실 목록 곁의 미리보기. 보기만 해서는 새 결과를 본 것으로 치지 않는다.
struct BenchPeek: View {
    let rows: [Bench]
    let now: Bench?
    let board: Board
    @Binding var pick: Int?
    @Environment(\.go) private var go
    @Environment(\.apart) private var apart
    @Environment(\.accessibilityReduceMotion) private var isCalm

    var body: some View {
        ScrollView {
            VStack(alignment: .leading, spacing: 20) {
                if let now {
                    head(rows.firstIndex { $0.id == now.id } ?? 0)
                    about(now)
                    if let line = now.line { Text(line).lineSpacing(5).type(15).textSelection(.enabled) }
                    HStack(spacing: 16) {
                        GlassButton(say("대화 열기"), nil, .main) { go(.thread(now.id)) }
                            .keyboardShortcut(.return, modifiers: .command)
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
            .padding(.horizontal, 32)
            .padding(.vertical, 28)
            .frame(maxWidth: .infinity)
        }
        .type(14)
        .foregroundStyle(Tone.text)
        .frame(maxWidth: .infinity, maxHeight: .infinity)
        .background(Tone.card)
    }

    private func head(_ i: Int) -> some View {
        HStack(spacing: 0) {
            Text(say("미리보기")).type(13, .medium)
            Spacer(minLength: 6)
            if rows.count > 1 {
                Text(verbatim: "\(i + 1) / \(rows.count)").type(12).monospacedDigit().padding(.trailing, 8)
                    .contentTransition(.numericText(value: Double(i)))
                    .animation(isCalm ? nil : .easeOut(duration: 0.17), value: i)
                    .accessibilityLabel(say("\(rows.count)개 중 \(i + 1)번째"))
                step(-1, from: i, .back, say("이전 미리보기"), .upArrow, "⌥↑")
                step(1, from: i, .next, say("다음 미리보기"), .downArrow, "⌥↓")
            }
        }
        .foregroundStyle(Tone.muted)
    }

    private func step(_ by: Int, from i: Int, _ icon: Icon, _ words: String, _ key: KeyEquivalent, _ sign: String) -> some View {
        Button { pick = rows[i + by].id } label: { Glyph(icon, 12, .medium).frame(width: 32, height: 32).contentShape(Rectangle()) }
            .buttonStyle(DimStyle())
            .disabled(!rows.indices.contains(i + by))
            .keyboardShortcut(key, modifiers: .option)
            .accessibilityLabel(words)
            .help("\(words) (\(sign))")
    }

    private func about(_ row: Bench) -> some View {
        VStack(alignment: .leading, spacing: 9) {
            Text(row.title).tracking(-0.45).lineSpacing(4).type(24, .bold).foregroundStyle(Tone.strong)
            Text([row.phase == .done ? nil : row.phase.name, row.project, row.maker].compactMap(\.self).joined(separator: "   ·   "))
                .type(13).foregroundStyle(Tone.muted)
        }
        .contentTransition(.opacity)
        .animation(isCalm ? nil : .easeOut(duration: 0.16), value: row.id)
    }
}

/// 프로젝트별 보기. 누르면 목록이 그 프로젝트의 것만으로 줄고, 또 누르면 풀린다.
private struct BenchRooms: View {
    let board: Board

    var body: some View {
        if !board.shares.isEmpty && board.word.isEmpty || board.room != nil {
            Tone.line.frame(height: 1)
            VStack(alignment: .leading, spacing: 4) {
                HStack(spacing: 8) {
                    Text(say("프로젝트별 보기")).type(14, .semibold).foregroundStyle(Tone.strong)
                    Spacer(minLength: 0)
                    if board.room != nil {
                        Button(say("전체 보기")) { board.room = nil }.type(13, .medium).foregroundStyle(Tone.muted).buttonStyle(DimStyle())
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
                Text(share.id).type(14, isOn ? .semibold : .medium).foregroundStyle(Tone.strong).lineLimit(1)
                Spacer(minLength: 2)
                Text(share.words).monospacedDigit().fixedSize().foregroundStyle(isOn || share.mine > 0 ? Tone.strong : Tone.muted)
                Glyph(isOn ? .close : .next, 11, isOn ? .semibold : .regular).foregroundStyle(isOn ? Tone.strong : Tone.muted)
            }
            .type(13)
            .padding(.horizontal, 8)
            .frame(minHeight: 38)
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

extension Bench {
    /// 맡은 모델. 모르면 AI 의 이름.
    var maker: String? { worker.map { $0.label ?? $0.ai.name } }
}

private extension Board.Share {
    var words: String { mine > 0 ? say("내 차례 \(mine)") : working > 0 ? say("하는 중 \(working)") : say("\(all)개") }
}
#endif
