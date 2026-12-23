import Carbon.HIToolbox
import PlopStore

/// 어느 앱에 있든 듣는 글쇠 하나. 이 길은 손쉬운 사용 허용이 없어도 된다.
final class HotKey {
    private var key: EventHotKeyRef?
    private var ear: EventHandlerRef?
    private let press: () -> Void

    /// 다른 앱이 이미 쓰고 있으면 nil.
    init?(_ summon: Summon, press: @escaping () -> Void) {
        self.press = press
        guard let mods = summon.mods else { return nil }
        var kind = EventTypeSpec(eventClass: OSType(kEventClassKeyboard), eventKind: UInt32(kEventHotKeyPressed))
        let me = Unmanaged.passUnretained(self).toOpaque()
        InstallEventHandler(GetApplicationEventTarget(), { _, _, me in
            guard let me else { return OSStatus(eventNotHandledErr) }
            Unmanaged<HotKey>.fromOpaque(me).takeUnretainedValue().press()
            return noErr
        }, 1, &kind, me, &ear)
        // 'plop'
        let id = EventHotKeyID(signature: 0x706C_6F70, id: 1)
        guard RegisterEventHotKey(UInt32(kVK_Space), mods, id, GetApplicationEventTarget(), 0, &key) == noErr else { return nil }
    }

    isolated deinit {
        if let key { UnregisterEventHotKey(key) }
        if let ear { RemoveEventHandler(ear) }
    }
}

private extension Summon {
    var mods: UInt32? {
        switch self {
        case .optionSpace: UInt32(optionKey)
        case .controlSpace: UInt32(controlKey)
        case .optionCommandSpace: UInt32(optionKey | cmdKey)
        case .off: nil
        }
    }
}
