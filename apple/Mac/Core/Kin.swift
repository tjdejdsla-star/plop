import PlopData
import PlopLink
import PlopStore

/// 내 Apple 계정의 아이폰이 QR 없이 이어지게, 본체가 준 말을 계정의 자리(iCloud 키체인)에 놓고 거둔다.
/// 켜고 끄는 것은 본체가 안다(설정 › 기기). 여기서는 그대로 따르기만 한다.
@MainActor final class Kin {
    private let core: Wire
    private let family = KindredKeychain.plop
    private var turn: Task<Void, Never>?

    init(_ core: LocalTransport) { self.core = Wire(core) }

    func tend() {
        guard let family else { return }
        turn = Task { [core, before = turn] in
            await before?.value
            // 본체가 아직 켜지지 않았으면 켜졌을 때 다시 불린다
            guard let new = try? await core.ask(API.family) else { return }
            // 키체인이 받지 않으면 폰은 QR 로 잇는다. 다음에 켤 때 다시 해 본다
            try? family.lay(new.code, for: new.room)
        }
    }
}
