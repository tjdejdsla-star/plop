#if os(macOS)
import AppKit
import PlopStore

/// 하는 일과 기다리는 일을 모두 멈춘다. 창이 하나도 없을 수 있어 앱의 물음 창으로 묻는다.
public enum StopAll {
    public static func ask(_ plop: Plop) {
        let count = plop.work.going.count
        guard count > 0 else { return plop.stopAll() }
        let ask = NSAlert()
        ask.messageText = say("모든 일을 멈출까요?")
        ask.informativeText = say("하는 일 \(count)개가 멈춰요. 멈춘 일은 스레드에서 다시 시작할 수 있어요.")
        ask.addButton(withTitle: say("모두 멈추기"))
        ask.addButton(withTitle: say("취소"))
        NSApp.activate()
        if ask.runModal() == .alertFirstButtonReturn { plop.stopAll(isSure: true) }
    }
}
#endif
