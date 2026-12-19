// plop 설치 앱 (vault-1210). 나눠 주는 dmg 안의 "plop 설치.app" 이 이것.
// 앱 안 Resources/ 에 install.command·uninstall.command·app/(plop) 이 있고, 이 앱은 묻고 → 스크립트를 돌리고 → 진행 글을 보여 준다.
// 만들기: tools/release/build_release.py --app
import AppKit

final class Runner: NSObject, NSApplicationDelegate {
    var window: NSWindow!
    var text: NSTextView!
    var closeButton: NSButton!
    let res = Bundle.main.resourceURL!
    let isKo = Locale.preferredLanguages.first?.hasPrefix("ko") ?? false

    func t(_ ko: String, _ en: String) -> String { isKo ? ko : en }

    func applicationDidFinishLaunching(_ n: Notification) {
        NSApp.setActivationPolicy(.regular)
        NSApp.activate(ignoringOtherApps: true)
        let installed = FileManager.default.fileExists(atPath: NSHomeDirectory() + "/Library/LaunchAgents/app.plop.server.plist")
        let a = NSAlert()
        if installed {
            a.messageText = t("plop 이 이미 이 Mac 에 있어요", "plop is already installed on this Mac")
            a.informativeText = t("새 판으로 바꿔도 설정·기록·맡긴 키는 그대로예요.", "Updating keeps your settings, history, and stored keys.")
            a.addButton(withTitle: t("새 판으로 바꾸기", "Update"))
            a.addButton(withTitle: t("그만", "Cancel"))
            a.addButton(withTitle: t("지우기", "Remove"))
        } else {
            a.messageText = t("plop 을 이 Mac 에 설치할까요?", "Install plop on this Mac?")
            a.informativeText = t("plop 은 이 Mac 에서 늘 켜져 있으면서 맡긴 일을 AI 들에게 나눠 줘요. 설치는 1분쯤 걸려요.", "plop runs quietly on your Mac and routes tasks to your installed AI tools. Setup takes about a minute.")
            a.addButton(withTitle: t("설치", "Install"))
            a.addButton(withTitle: t("그만", "Cancel"))
        }
        let r = a.runModal()
        if r == .alertFirstButtonReturn {
            run("install.command", env: [:], title: t("plop 설치", "Install plop"))
        } else if installed && r == .alertThirdButtonReturn {
            let d = NSAlert()
            d.messageText = t("설정과 기록(대화·일 기록)도 지울까요?", "Also remove settings and history?")
            d.informativeText = t("지우지 않으면 다시 설치할 때 이어서 써요. 작업 폴더(~/plop)의 결과물은 늘 남아요.", "Keeping them lets you resume if you reinstall later. Files in ~/plop are always kept.")
            d.addButton(withTitle: t("남기기", "Keep"))
            d.addButton(withTitle: t("지우기", "Remove"))
            let delData = d.runModal() == .alertSecondButtonReturn
            let k = NSAlert()
            k.messageText = t("맡겨 둔 AI 키도 Mac 열쇠고리에서 지울까요?", "Also remove stored AI keys from macOS Keychain?")
            k.addButton(withTitle: t("남기기", "Keep"))
            k.addButton(withTitle: t("지우기", "Remove"))
            let delKeys = k.runModal() == .alertSecondButtonReturn
            run("uninstall.command", env: ["PLOP_DEL_DATA": delData ? "1" : "0", "PLOP_DEL_KEYS": delKeys ? "1" : "0"], title: t("plop 지우기", "Remove plop"))
        } else {
            NSApp.terminate(nil)
        }
    }

    func makeWindow(_ title: String) {
        window = NSWindow(contentRect: NSRect(x: 0, y: 0, width: 560, height: 360), styleMask: [.titled, .closable], backing: .buffered, defer: false)
        window.title = title
        window.center()
        let scroll = NSScrollView(frame: NSRect(x: 20, y: 60, width: 520, height: 280))
        scroll.hasVerticalScroller = true
        scroll.borderType = .noBorder
        text = NSTextView(frame: scroll.bounds)
        text.isEditable = false
        text.font = NSFont.systemFont(ofSize: 13)
        text.textContainerInset = NSSize(width: 4, height: 6)
        text.autoresizingMask = [.width]
        scroll.documentView = text
        closeButton = NSButton(title: t("닫기", "Close"), target: self, action: #selector(close))
        closeButton.frame = NSRect(x: 450, y: 16, width: 90, height: 32)
        closeButton.isEnabled = false
        window.contentView?.addSubview(scroll)
        window.contentView?.addSubview(closeButton)
        window.makeKeyAndOrderFront(nil)
    }

    @objc func close() { NSApp.terminate(nil) }

    func append(_ s: String) {
        text.textStorage?.append(NSAttributedString(string: s, attributes: [.font: NSFont.systemFont(ofSize: 13), .foregroundColor: NSColor.labelColor]))
        text.scrollToEndOfDocument(nil)
    }

    func run(_ script: String, env: [String: String], title: String) {
        makeWindow(title)
        let p = Process()
        p.executableURL = URL(fileURLWithPath: "/bin/bash")
        p.arguments = [res.appendingPathComponent(script).path]
        var e = ProcessInfo.processInfo.environment
        e["PLOP_FROM_APP"] = "1"
        e["PLOP_LANG"] = isKo ? "ko" : "en"
        for (k, v) in env { e[k] = v }
        p.environment = e
        let pipe = Pipe()
        p.standardOutput = pipe
        p.standardError = pipe
        pipe.fileHandleForReading.readabilityHandler = { h in
            let d = h.availableData
            guard !d.isEmpty, let s = String(data: d, encoding: .utf8) else { return }
            DispatchQueue.main.async { self.append(s) }
        }
        p.terminationHandler = { _ in
            DispatchQueue.main.async {
                pipe.fileHandleForReading.readabilityHandler = nil
                self.closeButton.isEnabled = true
                self.closeButton.keyEquivalent = "\r"
            }
        }
        do { try p.run() } catch { append(t("시작하지 못했어요: ", "Failed to start: ") + "\(error.localizedDescription)\n"); closeButton.isEnabled = true }
    }
}

let app = NSApplication.shared
let d = Runner()
app.delegate = d
app.run()
