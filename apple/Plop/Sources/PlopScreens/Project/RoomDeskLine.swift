#if os(macOS)
import PlopData
import PlopDesign
import PlopStore
import PlopText
import SwiftUI

/// 방의 대화 한 줄.
struct RoomDeskLine: View {
    let pair: RoomPair
    let name: String
    @Environment(Plop.self) private var plop

    var body: some View {
        switch pair.item {
        case .said(_, let text, _, _):
            Text(text).textSelection(.enabled).modifier(MinePlate()).frame(maxWidth: .infinity, alignment: .trailing)
        case .reply(_, let text, let isWaiting, _):
            VStack(alignment: .leading, spacing: 7) {
                if !text.isEmpty { Snippet(Writing(text)).frame(maxWidth: .infinity, alignment: .leading) }
                if isWaiting { PlopDesign.Mark.running }
            }
        case .sent(_, let lines, let entry, let receipt, _):
            let known = Dictionary((plop.threads.board.rooms[name] ?? []).map { ($0.id, $0) }) { first, _ in first }
            WorkRows(rows: lines.map { line in WorkRows.Work(line, known[line.id], receipt?.parts.first { $0.thread == line.id }) }, room: name, entry: entry, receipt: receipt)
            // 영수증이 있으면 결과가 줄 안에 보인다
            if receipt == nil { ends }
        case .ask(_, let line, let text, let isOpen, _, _):
            // 아직 답하지 않은 물음은 쓰는 칸 위의 카드로 떠 있다
            if isOpen, !plop.work.turns.contains(where: { $0.thread == line.id }) { ResultLine(title: line.title, text: text, place: .thread(line.id)) }
        case .done: ends
        case .started, .step: EmptyView()
        }
    }

    private var ends: some View {
        ForEach(pair.done) { done in ResultLine(title: done.title, text: done.text, place: done.job.map(Place.result) ?? .thread(done.line)) }
    }
}

/// 따로 선 결과 한 줄. 누르면 오른쪽에서 본다.
private struct ResultLine: View {
    let title: String
    let text: String
    let place: Place
    @Environment(\.go) private var go

    var body: some View {
        Button { go(place) } label: {
            HStack(spacing: 12) {
                VStack(alignment: .leading, spacing: 5) {
                    Text(title).type(14, .medium).foregroundStyle(Tone.text)
                    Text(text).type(13).foregroundStyle(Tone.muted).lineLimit(3).multilineTextAlignment(.leading)
                }
                Spacer(minLength: 0)
                Glyph(.noteSide, 12).foregroundStyle(Tone.muted)
            }
            .padding(.vertical, 7)
            .padding(.horizontal, 5)
            .contentShape(Rectangle())
        }
        .buttonStyle(DimStyle())
    }
}

/// 나눠 맡긴 스레드들: 테두리 있는 카드 하나에 머리(몇 개로 나눴고 몇 개 끝났나)와 줄.
struct WorkRows: View {
    struct Work: Identifiable {
        let id: Int
        let title: String
        let sub: String?
        let ai: AI?
        let phase: Bench.Phase
        let job: Int?
        /// 작업실에 있는 줄이면 오른쪽 누르기 메뉴가 있다.
        let row: Bench?

        init(_ row: Bench) { self.init(nil, row, nil) }

        init(_ line: Room.Line?, _ row: Bench?, _ part: Receipt.Part?) {
            id = line?.id ?? row?.id ?? 0
            title = row?.title ?? line?.title ?? ""
            sub = part.flatMap { $0.text.isEmpty ? nil : $0.text } ?? row?.line
            ai = part?.engine ?? row?.worker?.ai
            phase = row?.phase ?? line?.phase ?? .done
            job = part?.id ?? row?.job
            self.row = row
        }

        var isOver: Bool { phase == .fresh || phase == .done }
    }

    let rows: [Work]
    /// 이 방에서 맡긴 것이면 그 방의 이름과 요청의 번호. 있으면 머리를 그린다.
    var room: String?
    var entry: Int?
    var receipt: Receipt?
    @State private var hand = Hand()
    @Environment(Plop.self) private var plop
    @Environment(\.go) private var go

    var body: some View {
        VStack(spacing: 0) {
            if let room, let entry {
                head(entry, room)
                Rectangle().fill(Tone.line).frame(height: 1)
            }
            ForEach(rows) { row in
                if row.id != rows.first?.id { Rectangle().fill(Tone.line).frame(height: 1) }
                WorkRow(line: row, hand: hand)
            }
            if let room, let receipt, receipt.done > 0 {
                Rectangle().fill(Tone.line).frame(height: 1)
                gather(receipt.id, room)
            }
        }
        .clipShape(shape)
        .overlay { shape.strokeBorder(Tone.line).allowsHitTesting(false) }
    }

    private var shape: RoundedRectangle { RoundedRectangle(cornerRadius: 14, style: .continuous) }

    private func head(_ entry: Int, _ room: String) -> some View {
        let done = rows.count(where: \.isOver)
        return Button { go(.receipt(entry, in: room)) } label: {
            HStack(spacing: 10) {
                Text(rows.count > 1 ? say("\(rows.count)개 스레드로 나눔") : say("스레드 1개")).type(13, .semibold).foregroundStyle(Tone.text)
                if rows.count > 1 {
                    HStack(spacing: 3) {
                        ForEach(0..<min(rows.count, 8), id: \.self) { i in Capsule().fill(i < done ? Tone.text : Tone.edge).frame(width: 16, height: 3) }
                    }
                    Text(verbatim: "\(done) / \(rows.count)").type(13, .medium).monospacedDigit().foregroundStyle(Tone.muted)
                }
                Glyph(.next, 10, .medium).foregroundStyle(Tone.muted)
                Spacer(minLength: 0)
            }
            .padding(.horizontal, 14)
            .frame(height: 38)
        }
        .buttonStyle(DeskStyle(radius: 0))
        .background(Tone.side)
        .help(say("요청과 결과"))
    }

    private func gather(_ receipt: Int, _ room: String) -> some View {
        Button { plop.gather(receipt, in: room) } label: {
            HStack(spacing: 6) {
                Glyph(.gather, 13, .medium)
                Text(say("결과 모아 묻기"))
            }
            .type(13, .medium)
            .foregroundStyle(Tone.muted)
            .padding(.horizontal, 14)
            .frame(maxWidth: .infinity, minHeight: 38, alignment: .trailing)
        }
        .buttonStyle(DeskStyle(radius: 0))
    }
}

private struct WorkRow: View {
    let line: WorkRows.Work
    let hand: Hand
    @Environment(Plop.self) private var plop
    @Environment(\.go) private var go
    @Environment(\.apart) private var apart

    var body: some View {
        if let row = line.row {
            if hand.deed(on: row.id) == .rename {
                RenameField(row.title, done: hand.drop) { plop.rename(thread: row.id, $0) }.padding(.horizontal, 14).frame(height: 54)
            } else {
                face
                    .heldMenu { ThreadMenu(row: row, plop: plop, hand: hand, apart: apart, picks: false).groups }
                    .popup(hand.isOpen(on: row.id)) { ThreadPanel(row: row, deed: hand.deed(on: row.id)) }
            }
        } else {
            face
        }
    }

    private var face: some View {
        HStack(spacing: 6) {
            Button { go(.thread(line.id)) } label: {
                HStack(spacing: 12) {
                    HStack(spacing: 7) {
                        ThreadDot(ai: line.ai)
                        Text(line.ai?.name ?? say("자동")).lineLimit(1)
                    }
                    .foregroundStyle(Tone.muted)
                    .frame(width: 76, alignment: .leading)
                    VStack(alignment: .leading, spacing: 2) {
                        Text(line.title).type(14, .semibold).foregroundStyle(Tone.text).lineLimit(1)
                        if let sub = line.sub { Text(sub).type(13).foregroundStyle(Tone.faint).lineLimit(1) }
                    }
                    .frame(maxWidth: .infinity, alignment: .leading)
                    line.phase.treeMark.frame(width: 16).help(line.phase == .done ? "" : line.phase.name)
                }
                .type(13, .medium)
                .padding(.leading, 14)
                .frame(height: 54)
                .contentShape(Rectangle())
            }
            .buttonStyle(DimStyle())
            .accessibilityValue(line.phase == .done ? "" : line.phase.name)
            if let job = line.job {
                DeskButton(.noteSide, say("\(line.title) 결과 검토"), size: 12.5) { go(.result(job)) }
            } else if let job = going {
                DeskButton(.noteSide, say("작업 과정 보기"), size: 12.5) { go(.job(job)) }
            } else {
                Color.clear.frame(width: 30, height: 1)
            }
        }
        .padding(.trailing, 7)
        .task { if line.job == nil { plop.threads.recent.know() } }
    }

    /// 아직 결과가 없는 스레드에서 하고 있는 일. 작업실의 줄에는 없어서 스레드 목록에서 찾는다.
    private var going: Int? { plop.threads.recent.value?.first { $0.id == line.id }?.steps.last { $0.job != nil }?.job }
}
#endif
