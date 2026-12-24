import PlopData
import PlopDesign
import PlopStore
import PlopText
import SwiftUI

extension Pen {
    /// 그 요청의 결과를 모아 달라는 말을 쓰는 칸에 넣는다. 스레드를 골라 둔 채면 그 말이 스레드들로 가 버리므로 넣지 않는다.
    func gather(_ receipt: Int) -> Bool {
        guard targets.isEmpty else { return false }
        let ask = say("요청 #\(receipt) 결과를 모아 완료한 내용과 남은 쟁점을 정리해 줘.")
        if text.contains(ask) { isTyping = true } else { put(ask) }
        return true
    }
}

extension Plop {
    /// 방의 쓰는 칸에. 넣지 못했으면 까닭을 알린다.
    func gather(_ receipt: Int, in room: String) {
        if !pens[.room(room)].gather(receipt) { remark(say("작성 중인 스레드 요청 있음 · 보낼 곳 확인")) }
    }
}

extension Receipt.Part {
    var sign: PlopDesign.Mark {
        switch state {
        case .working: .running
        case .waiting: .waiting
        case .over, .stopped, .canceled: .none
        }
    }

    /// 결과가 없이 끝난 까닭.
    var end: String? {
        switch state {
        case .stopped: say("작업 중단")
        case .canceled: say("취소됨")
        default: nil
        }
    }
}

/// 맡길 때 고른 폴더와 권한. 지나간 것을 보일 뿐이라 여기서 바꾸지 않는다.
struct ReceiptContext: View {
    let receipt: Receipt

    var body: some View {
        VStack(alignment: .leading, spacing: 10) {
            if let folder = receipt.folder {
                Text(say("원본")).type(13, .semibold)
                Text(folder).foregroundStyle(Tone.faint).textSelection(.enabled)
            }
            if !receipt.refs.isEmpty {
                Text(say("참고 폴더")).type(13, .semibold)
                ForEach(receipt.refs, id: \.self) { path in Text(path).foregroundStyle(Tone.faint).textSelection(.enabled) }
            }
            if let level = receipt.level { Text(say("권한 · \(level)")).type(13, .medium) }
        }
        .type(13)
        .foregroundStyle(Tone.text)
        .fixedSize(horizontal: false, vertical: true)
        .frame(maxWidth: .infinity, alignment: .leading)
        .accessibilityElement(children: .contain)
    }
}

/// 아직 도는 일이 있는 동안 영수증을 새로 읽는다. 걸음은 소식으로 오지 않는다.
struct ReceiptWatch: ViewModifier {
    let shelf: Shelf<Receipt>

    func body(content: Content) -> some View {
        content.task(id: shelf.value?.isGoing) {
            while !Task.isCancelled, shelf.value?.isGoing == true {
                try? await Task.sleep(for: .seconds(4))
                if !Task.isCancelled { await shelf.reload() }
            }
        }
    }
}

#if os(iOS)
/// 맡긴 요청 하나의 영수증: 스레드마다 무엇을 맡겼고 무엇이 돌아왔나.
struct RoomReceipt: View {
    let id: Int
    let room: String
    @Environment(Plop.self) private var plop
    @Environment(\.go) private var go
    @Environment(\.leave) private var leave

    var body: some View {
        let shelf = plop.projects.receipt(id, in: room)
        Leaf(say("요청 #\(id)"), .plain) {
            Loaded(shelf, asLine: Space.side) { receipt in
                ScrollView {
                    LazyVStack(alignment: .leading, spacing: 18) {
                        if receipt.hasContext { ReceiptContext(receipt: receipt).padding(.horizontal, 12) }
                        ForEach(receipt.parts) { card($0) }
                    }
                    .padding(.horizontal, Space.side)
                    .padding(.bottom, 40)
                    .frame(maxWidth: Extent.home)
                    .frame(maxWidth: .infinity)
                }
                .lifts()
                .bottomBar {
                    if receipt.done > 0 {
                        WideButton(say("결과 모아 묻기")) {
                            plop.gather(id, in: room)
                            leave?()
                        }
                    }
                }
            } wait: {
                ProgressView().frame(maxWidth: .infinity, maxHeight: .infinity, alignment: .top).padding()
            }
        }
        .modifier(ReceiptWatch(shelf: shelf))
    }

    private func card(_ part: Receipt.Part) -> some View {
        VStack(alignment: .leading, spacing: 12) {
            HStack(spacing: 8) {
                if let ai = part.engine { EngineDot(ai.dot) }
                Text(part.title).type(16, .semibold).lineLimit(3)
                Spacer(minLength: 0)
                part.sign
            }
            .accessibilityElement(children: .combine)
            Text(part.request).foregroundStyle(Tone.faint).textSelection(.enabled)
            if !part.text.isEmpty {
                Text(part.text).type(15).lineSpacing(4).textSelection(.enabled)
            } else if let end = part.end {
                Text(end).foregroundStyle(Tone.faint)
            }
            if let thread = part.thread {
                Button { go(.thread(thread)) } label: {
                    HStack {
                        Text(say("스레드 열기"))
                        Spacer(minLength: 0)
                        Glyph(.next, 11)
                    }
                    .frame(minHeight: 44)
                    .contentShape(Rectangle())
                }
                .buttonStyle(PressStyle())
            }
        }
        .type(14)
        .foregroundStyle(Tone.strong)
        .frame(maxWidth: .infinity, alignment: .leading)
        .padding(EdgeInsets(top: 16, leading: 16, bottom: 5, trailing: 16))
        .background(Tone.fill.opacity(0.6), in: RoundedRectangle(cornerRadius: 18))
    }
}
#endif
