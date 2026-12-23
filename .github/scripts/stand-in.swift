// plop 의 Mac 앱을 대신하는 빈 창. 공개 저장소에는 Mac 앱의 소스가 없어, 처음 깔기가 끝난 뒤 앱을 제자리에 놓고 여는 일은 이것으로 시험한다.
import AppKit

let window = NSWindow(contentRect: NSRect(x: 0, y: 0, width: 900, height: 600), styleMask: [.titled, .closable], backing: .buffered, defer: false)
window.title = "plop"
window.contentView = NSTextField(labelWithString: "stand-in for the plop Mac app")
window.center()
window.makeKeyAndOrderFront(nil)
NSApplication.shared.setActivationPolicy(.regular)
NSApplication.shared.activate(ignoringOtherApps: true)
NSApplication.shared.run()
