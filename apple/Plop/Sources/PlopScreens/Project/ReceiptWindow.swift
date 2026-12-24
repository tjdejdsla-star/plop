#if os(macOS)
import PlopData
import PlopDesign
import PlopStore
import PlopText
import SwiftUI

/// 맡긴 요청 하나의 창: 그때 고른 폴더와 권한, 스레드마다 맡긴 말과 돌아온 결과.
public struct ReceiptWindow: View {
    private let id: Int
    private let room: String
    private let close: () -> Void
    @Environment(Plop.self) private var plop
    @Environment(\.go) private var go

    public init(_ id: Int, in room: String, close: @escaping () -> Void) {
        self.id = id
        self.room = room
        self.close = close
    }

    public var body: some View {
        let shelf = plop.projects.receipt(id, in: room)
        SheetFrame(say("요청 #\(id)"), close: close) {
            Loaded(shelf, asLine: 0) { receipt in
                VStack(alignment: .leading, spacing: 16) {
                    if let basis = receipt.basis {
                        BasisLines(basis)
                        Divider()
                    }
                    ForEach(receipt.parts) { part($0) }
                    if receipt.done > 0 {
                        DeskPill(say("결과 모아 묻기"), isMain: true, isBig: true) {
                            close()
                            plop.gather(id, in: room)
                        }
                    }
                }
            } wait: {
                PlopDesign.Mark.running
            }
        }
        .modifier(ReceiptWatch(shelf: shelf))
    }

    @ViewBuilder private func part(_ part: Receipt.Part) -> some View {
        HStack {
            Text(part.title).type(15, .semibold)
            Spacer(minLength: 0)
            DeskButton(.noteSide, say("이 작업 검토")) {
                close()
                go(.result(part.id))
            }
        }
        Text(part.request).foregroundStyle(Tone.muted).textSelection(.enabled)
        if !part.text.isEmpty {
            Snippet(Writing(part.text)).textLook(.small).frame(maxWidth: .infinity, alignment: .leading)
        } else if let end = part.end {
            Text(end).foregroundStyle(Tone.faint)
        } else {
            part.sign
        }
        Divider()
    }
}

/// 프로젝트의 메모 창: 설명, 그 스레드들에 남긴 메모, 더 볼 곳.
public struct NoteWindow: View {
    private let project: String
    private let close: () -> Void
    @Environment(Plop.self) private var plop
    @Environment(\.go) private var go

    public init(_ project: String, close: @escaping () -> Void) {
        self.project = project
        self.close = close
    }

    public var body: some View {
        SheetFrame(say("\(project) 메모"), close: close) {
            VStack(alignment: .leading, spacing: 14) {
                if let about { Text(about).textSelection(.enabled).padding(.bottom, 6) }
                ForEach(memos) { memo in SheetRow(memo.title, .memo, sub: memo.gist) { go(.memo(memo.id)) } }
                SheetRow(say("프로젝트 관리"), .project) { go(.room(project, .setup)) }
                SheetRow(say("메모장 열기"), .memo) { go(.memos) }
            }
        }
        .task { await plop.memos.page.watch() }
    }

    private var about: String? { plop.projects.cards.value?.first { $0.name == project }?.about }
    private var memos: [Memo] {
        let inside = Set((plop.threads.board.rooms[project] ?? []).map(\.id))
        return (plop.memos.page.value?.items ?? []).filter { $0.thread.map(inside.contains) == true }
    }
}
#endif
