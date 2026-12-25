import PlopData
import PlopDesign
import PlopStore
import SwiftUI

extension Room {
    var at: Date? {
        switch self {
        case .said(_, _, let at, _), .reply(_, _, _, let at), .sent(_, _, _, _, let at), .started(_, _, let at), .step(_, _, _, _, _, let at),
            .ask(_, _, _, _, _, let at), .done(_, _, _, _, _, _, let at):
            at
        }
    }
}

extension [Room] {
    /// 앞서 받은 것(self)에 새로 받은 것을 잇는다. 새 쪽에 있는 데부터는 새것을 쓰고, 이어지지 않으면 새것만 남긴다.
    func joined(_ page: [Room]) -> [Room] {
        let new = Set(page.map(\.id))
        guard let cut = firstIndex(where: { new.contains($0.id) }) else { return page.isEmpty ? self : page }
        return self[..<cut] + page
    }
}

#if os(macOS)
/// 보내는 중이거나 아직 못 보낸 말.
struct RoomSending: View {
    let sending: Sending
    @Environment(Plop.self) private var plop

    var body: some View {
        VStack(alignment: .trailing, spacing: Space.tight) {
            Text(sending.line.shown).modifier(MinePlate()).opacity(0.6)
            if case .failed(let why) = sending.state {
                HStack(spacing: Space.small) {
                    Text(why).type(.sub).foregroundStyle(Tone.faint)
                    GlassButton(say("지우기"), size: .small) { plop.discard(sending.id) }
                    GlassButton(say("다시 보내기"), .retry, size: .small) { plop.resend(sending.id) }
                }
            } else if sending.state == .waiting {
                Text(say("이어지면 보낼게요")).type(.sub).foregroundStyle(Tone.faint)
            }
        }
        .frame(maxWidth: .infinity, alignment: .trailing)
    }
}
#endif
