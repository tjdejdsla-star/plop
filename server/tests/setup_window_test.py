# -*- coding: utf-8 -*-
"""설치 창은 시스템 설정 때문에 비켰다가 원래 자리로 돌아온다 (mac/setup/Guide.swift).

Mac 에서 안내 코드를 그대로 짓고, 설정 창이 있는 것처럼 꾸며 돌린다. 진짜 시스템 설정은 건드리지 않고,
설치 창은 투명하게, 안내 알약과 어둠은 띄우지 않는다. 실행: python3 tests/setup_window_test.py
"""
import os, shutil, subprocess, sys, tempfile
import _tools

if sys.platform != "darwin" or not shutil.which("swiftc"):
    print("건너뜀: Mac 과 swiftc 가 있어야 해요")
    sys.exit(0)

REPO = os.path.dirname(os.path.dirname(os.path.dirname(os.path.abspath(__file__))))
with open(os.path.join(REPO, "mac", "setup", "Guide.swift"), encoding="utf-8") as f:
    src = f.read()
for old, new, count in (
    ('"com.apple.systempreferences"', '"app.plop.test.none"', 1),
    ("Self.app()", "Self.fakeApp()", 3),
    ("Self.seen()", "Self.fakeSeen()", 2),
    ("panel.orderFrontRegardless()", "_ = panel", 1),
    ("if on || Self.away(from: one, all) { shade.lift() } else { shade.lie(under: one.number, level: one.layer, "
     "next: all.drop { $0.number != one.number }.dropFirst().first?.number) }", "_ = all", 1),
):
    assert src.count(old) == count, "Guide.swift 가 바뀌었어요: " + old
    src = src.replace(old, new)

CHECK = r'''
enum Setup { static let paper = NSColor.white }
@MainActor var fake: CGRect? = nil
@MainActor struct Settings {
    let processIdentifier: pid_t = 99999
    let isActive = true
    func hide() { fake = nil }
    func terminate() { fake = nil }
}
extension Guide {
    private static func fakeApp() -> Settings? { fake == nil ? nil : Settings() }
    private static func fakeSeen() -> [Seen] { fake.map { [Seen(number: 7, layer: 0, pid: 99999, box: $0)] } ?? [] }
}
@main struct Check {
    @MainActor static func wait(_ t: Double) { RunLoop.main.run(until: Date().addingTimeInterval(t)) }
    @MainActor static func say(_ name: String, _ ok: Bool) { print((ok ? "1 " : "0 ") + name) }
    @MainActor static func main() {
        _ = NSApplication.shared
        NSApp.setActivationPolicy(.prohibited)
        let screen = NSScreen.screens.first!.visibleFrame, top = NSScreen.screens.first!.frame.maxY
        let w = NSWindow(contentRect: NSRect(x: 0, y: 0, width: 460, height: 560), styleMask: [.titled, .closable], backing: .buffered, defer: false)
        w.isReleasedWhenClosed = false
        w.alphaValue = 0
        w.ignoresMouseEvents = true
        w.setFrameOrigin(NSPoint(x: screen.midX - 230, y: screen.midY - w.frame.height / 2))
        w.orderFrontRegardless()
        let start = w.frame.origin
        // 화면 가운데의 설정 창. CGWindowList 처럼 왼쪽 위가 0
        let settings = CGRect(x: screen.midX - 360, y: top - screen.midY - 300, width: 720, height: 600)
        func moved() -> Bool { abs(w.frame.origin.x - start.x) > 50 }
        func back() -> Bool { abs(w.frame.origin.x - start.x) < 1 && abs(w.frame.origin.y - start.y) < 1 }
        let g = Guide()
        func reply() {
            g.request?.replied(path: "/internal/direct", body: #"{"action":"settings","pane":"screen"}"#,
                               status: 200, text: #"{"ok":true}"#)
            wait(1.2)
        }
        func open(_ box: CGRect) {
            g.show(.init(), for: "screen", beside: w) {}
            fake = box
            reply()
        }

        open(settings); say("설정이 열리면 옆으로 비켜요", moved())
        g.done(); wait(0.4); g.close(); wait(0.6); say("권한을 켜고 끝나면 원래 자리", back())
        say("설치 중에 연 설정은 닫아요", fake == nil)
        fake = settings
        g.show(.init(), for: "screen", beside: w) {}; wait(0.6)
        say("이번 요청에 답이 오기 전에는 비키지 않아요", back())
        reply(); say("먼저 열어 둔 설정도 이번 안내가 시작되면 비켜요", moved())
        g.close(); wait(0.6); say("사용자가 연 설정은 두고 설치 창만 돌아와요", fake == settings && back())
        fake = nil
        open(settings); fake = nil; wait(3); say("설정 창을 직접 닫으면 원래 자리", back())
        fake = settings; wait(1.2); say("설정을 다시 열면 또 비켜요", moved())
        fake = nil; wait(0.8); say("설정이 잠깐 안 보일 때는 그대로", moved())
        fake = settings; wait(1); g.hide(); wait(0.3)
        open(settings.offsetBy(dx: 300, dy: 0)); g.done(); wait(1.4); g.close(); wait(0.6); say("권한을 이어 켜도 맨 처음 자리", back())
        open(settings); g.hide(); wait(0.3); g.close(); wait(0.6); say("건너뛰고 끝내도 원래 자리", back())
        w.setFrameOrigin(NSPoint(x: screen.minX + 4, y: screen.minY + 4))
        let corner = w.frame.origin
        open(CGRect(x: screen.maxX - 500, y: top - screen.maxY, width: 480, height: 300)); g.close(); wait(0.4)
        say("겹치지 않으면 움직이지 않아요", w.frame.origin == corner)
    }
}
'''

with tempfile.TemporaryDirectory(prefix="plop-setup-window-") as tmp:
    code, app = os.path.join(tmp, "check.swift"), os.path.join(tmp, "check")
    with open(code, "w", encoding="utf-8") as f:
        f.write(src + CHECK)
    subprocess.run(["swiftc", "-suppress-warnings", "-parse-as-library", code, "-o", app], check=True, timeout=300)
    said = subprocess.run([app], capture_output=True, text=True, check=True, timeout=120).stdout.splitlines()

check = _tools.Check(stop=False)
for line in said:
    check(line[2:], line.startswith("1 "))
check("열두 가지를 모두 봤어요", len(said) == 12, said)
print("모두 통과" if not check.bad else "실패: " + ", ".join(check.bad))
sys.exit(1 if check.bad else 0)
