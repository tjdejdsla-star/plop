#if os(iOS)
import PlopData
import PlopDesign
import PlopStore
import SwiftUI

/// 펼친 프로젝트: 스레드들, 더 보기, 맨 아래의 단추들.
struct ProjectBody: View {
    let shelf: ProjectShelf
    let hand: Hand
    let acts: [[MenuItem]]
    let isWhole: Bool
    let more: () -> Void
    let ask: () -> Void
    @Environment(Plop.self) private var plop
    @Environment(\.go) private var go

    private static let short = 5

    var body: some View {
        let shown = isWhole ? shelf.lines[...] : shelf.lines.prefix(Self.short)
        ForEach(shown) { line in
            switch line {
            case .thread(let row): ProjectThread(row: row, hand: hand)
            case .turn(let turn): ProjectLine(title: turn.title, sub: turn.need.text, phase: .mine) { go(.turns) }
            case .todo(let todo): ProjectLine(title: todo.title, sub: todo.due ?? todo.from ?? say("내 차례"), phase: .mine) { go(.turns) }
            }
        }
        if shelf.lines.isEmpty {
            Text(say("작업 없음")).type(.sub).foregroundStyle(Tone.faint).padding(.leading, ProjectSize.text).frame(minHeight: Extent.row)
        }
        if shelf.lines.count > shown.count { rest(shelf.lines.count - shown.count) }
        foot
    }

    private func rest(_ count: Int) -> some View {
        Button { withAnimation(Move.small) { more() } } label: {
            HStack(spacing: 6) {
                Text(say("\(count)개 더 보기")).type(.sub, .medium)
                Glyph(.down, 11, .semibold)
            }
            .foregroundStyle(Tone.faint)
            .padding(.leading, ProjectSize.text)
            .frame(maxWidth: .infinity, minHeight: Extent.row, alignment: .leading)
            .contentShape(Rectangle())
        }
        .buttonStyle(PressStyle())
    }

    private var foot: some View {
        HStack(spacing: Space.small) {
            Spacer(minLength: 0)
            if shelf.isLoose {
                GlassButton(say("맡기기"), .plus, size: .small, action: ask)
            } else {
                GlassButton(say("대화하기"), .talk, size: .small) {
                    plop.pens[.room(shelf.name)].isTyping = true
                    go(.room(shelf.name))
                }
            }
            if shelf.made > 0 { GlassButton(say("만든 것 \(shelf.made)"), size: .small) { go(.made(in: shelf.name)) } }
            if !shelf.isLoose {
                Menu { MenuLines(acts) } label: {
                    Glyph(.dots, 13, .semibold).foregroundStyle(Tone.strong)
                        .frame(width: 32, height: 32)
                        .glass(Circle(), interactive: true)
                        .frame(width: 40, height: 32)
                        .contentShape(Rectangle())
                }
                .accessibilityLabel(say("\(shelf.name) 메뉴"))
            }
        }
        .padding(.leading, ProjectSize.text)
        .padding(.trailing, 16)
        .padding(.bottom, Space.medium)
    }
}

/// 펼친 곳의 스레드 하나. 메뉴와 미는 단추는 작업실의 줄과 같다.
private struct ProjectThread: View {
    let row: Bench
    let hand: Hand
    @Environment(Plop.self) private var plop
    @Environment(\.go) private var go

    var body: some View {
        if hand.deed(on: row.id) == .rename {
            RenameField(row.title, done: hand.drop) { plop.rename(thread: row.id, $0) }.padding(.horizontal, Space.side)
        } else {
            let menu = ThreadMenu(row: row, plop: plop, hand: hand, apart: nil, picks: false)
            VStack(alignment: .leading, spacing: 0) {
                ProjectLine(title: row.title, sub: sub, phase: row.phase, ai: row.worker?.ai, isPinned: row.isPinned, isDraft: !row.draft.isEmpty) {
                    go(.thread(row.id))
                }
                .background(Tone.page)
                .heldMenu { menu.groups }
                .popup(hand.isOpen(on: row.id)) { ThreadPanel(row: row, deed: hand.deed(on: row.id)) }
                .slides(row.title, inset: 0) { menu.slides }
                pictures
            }
        }
    }

    private var sub: String? {
        let first = [.fresh, .done].contains(row.phase) ? plop.firstTime(of: row.job) : nil
        let words = [plop.threads.board.twins.contains(row.id) ? "#\(row.id)" : nil, first ?? row.line].compactMap(\.self)
        return words.isEmpty ? nil : words.joined(separator: " · ")
    }

    @ViewBuilder private var pictures: some View {
        if [.fresh, .done].contains(row.phase), let job = row.job, let outcome = plop.work.outcome(of: job), !outcome.faces.isEmpty {
            // 선은 AI 점 바로 아래에서 내려온다
            ResultStrip(faces: outcome.faces, rise: sub == nil ? 13 : 32, words: row.title) { go(.result(job)) }
                .padding(.leading, ProjectSize.text - ProjectSize.dot)
                .padding(.bottom, Space.small)
        }
    }
}

/// 한 줄의 꼴.
private struct ProjectLine: View {
    let title: String
    let sub: String?
    let phase: Bench.Phase
    var ai: AI?
    var isPinned = false
    var isDraft = false
    let action: () -> Void

    var body: some View {
        Button(action: action) {
            HStack(spacing: Space.small) {
                VStack(alignment: .leading, spacing: 4) {
                    HStack(spacing: 6) {
                        Text(title).type(.row).foregroundStyle(phase == .done ? Tone.muted : Tone.strong).lineLimit(1).hangs(ai?.dot)
                        if isPinned { Glyph(.pin, 10, .medium).foregroundStyle(Tone.trace).accessibilityLabel(say("고정")) }
                    }
                    if let sub { Text(sub).type(.sub).foregroundStyle(Tone.faint).lineLimit(1) }
                }
                Spacer(minLength: Space.small)
                if isDraft { DraftSign() }
                PhaseSign(phase: phase)
            }
            .padding(.leading, ProjectSize.text)
            .padding(.trailing, ProjectSize.sign)
            .padding(.vertical, Space.small)
            .frame(maxWidth: .infinity, minHeight: sub == nil ? Extent.row : Extent.rowTall, alignment: .leading)
            .contentShape(Rectangle())
        }
        .buttonStyle(PressStyle())
    }
}

/// 결과의 작은 그림들. 선 하나가 위에서 내려와 그림의 가운데 높이에 닿는다.
private struct ResultStrip: View {
    let faces: [Outcome.Face]
    let rise: CGFloat
    let words: String
    let open: () -> Void

    private static let most = 2

    var body: some View {
        HStack(spacing: 6) {
            ForEach(faces.prefix(Self.most)) { face in
                Button(action: open) { picture(face) }.buttonStyle(DimStyle()).accessibilityLabel(say("\(words) 결과"))
            }
            if faces.count > Self.most { Text(verbatim: "+\(faces.count - Self.most)").type(.tag).foregroundStyle(Tone.faint).padding(.leading, 2) }
        }
        .padding(.leading, ProjectSize.dot)
        .background(alignment: .leading) {
            Stem(rise: rise).stroke(Tone.trace, style: StrokeStyle(lineWidth: 1, lineCap: .round)).frame(width: 12, height: 36)
                .allowsHitTesting(false).accessibilityHidden(true)
        }
    }

    private func picture(_ face: Outcome.Face) -> some View {
        ZStack {
            Tone.fill
            if let media = face.media { Photo(media.path, width: 52, height: 36, radius: 0) } else { Glyph(.text, 16, .light).foregroundStyle(Tone.faint) }
        }
        .frame(width: 52, height: 36)
        .clipShape(RoundedRectangle(cornerRadius: 8, style: .continuous))
        .overlay { RoundedRectangle(cornerRadius: 8, style: .continuous).strokeBorder(Tone.line, lineWidth: 1) }
        .contentShape(Rectangle())
    }
}

/// 위에서 내려와 오른쪽으로 굽는 선.
private nonisolated struct Stem: Shape {
    let rise: CGFloat

    func path(in rect: CGRect) -> Path {
        var path = Path()
        let corner = CGPoint(x: rect.minX + 0.5, y: rect.midY)
        path.move(to: CGPoint(x: corner.x, y: rect.minY - rise))
        path.addArc(tangent1End: corner, tangent2End: CGPoint(x: rect.maxX, y: corner.y), radius: 9)
        path.addLine(to: CGPoint(x: rect.maxX, y: corner.y))
        return path
    }
}

extension Outcome {
    /// 결과의 작은 그림 한 칸. 그림이 없는 문서면 media 가 없다.
    struct Face: Identifiable {
        let id: Int
        let media: Media?
    }

    /// 소리는 보일 것이 없어 뺀다.
    var faces: [Face] {
        let shown = shows.filter { $0.kind != .audio }.map { show in
            show.kind == .pair ? show.after : show.thumb ?? (show.kind == .image ? show.media : nil)
        }
        return (shown.isEmpty && thumb != nil ? [thumb] : shown).enumerated().map { Face(id: $0.offset, media: $0.element) }
    }
}
#endif
