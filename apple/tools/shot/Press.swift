// 눌러 봐야 아는 것을 스스로 살핀다: 작은 메뉴가 열리고 닫히는지, 되묻는지, 되돌리는지, 끌어 바꾼 너비가 남는지.
// 누를 자리는 창을 찍어 보이는 글을 읽어 찾는다. 그래서 가려지거나 잘린 것은 누르지 못하고 드러난다.
// 마우스와 글쇠는 이 앱의 창에만 보낸다. 쓰고 있는 마우스는 움직이지 않는다. tools/shot.sh press 로 돌린다.
#if os(macOS)
import PlopDesign
import SwiftUI
import Vision

@Observable final class PressBench {
    var open = false
    var asking = false
    var part = "대화"
    var row = 1
    var quiet = false
    var width: CGFloat = 0
    var word = ""
    var finding = false
    var lines = 3
    var place = ScrollPosition()
    /// 대화의 줄마다 창에서의 자리.
    @ObservationIgnored var spots: [Int: CGFloat] = [:]
    var done: [String] = []
    let toasts = Toasts()
    private(set) var failures = 0
    @ObservationIgnored fileprivate var window = NSWindow()

    func run(in window: NSWindow) async {
        self.window = window
        await rest()
        await menu()
        await menuKeys()
        await asks()
        await picks()
        await finds()
        await undoing()
        await following()
        await split()
        print(failures == 0 ? "모두 됨" : "틀린 것 \(failures)개")
    }

    private func menu() async {
        await click("더 보기")
        expect(open && find("고정") != nil, "단추를 누르면 메뉴가 열림")
        await click(CGPoint(x: 520, y: 40))
        expect(!open && find("고정") == nil, "바깥을 누르면 닫힘")
        await click("더 보기")
        await click("고정")
        expect(!open && done == ["고정"], "줄을 누르면 한 번 하고 닫힘 \(done)")
        await click("더 보기")
        await click("모두 지우기")
        expect(open && done == ["고정"] && find("취소") != nil, "되돌릴 수 없는 줄은 그 자리에서 되물음")
        await click("모두 지우기")
        expect(!open && done == ["고정", "모두 지우기"], "한 번 더 누르면 함 \(done)")
    }

    private func menuKeys() async {
        done = []
        await click("더 보기")
        await key(125, "\u{F701}")
        await key(125, "\u{F701}")
        await key(36, "\r")
        expect(done == ["이름 바꾸기"], "아래 화살표 두 번과 돌아옴 글쇠로 둘째 줄을 고름 \(done)")
        await click("더 보기")
        await key(53, "\u{1B}")
        expect(!open, "esc 로 닫힘")
    }

    private func asks() async {
        done = []
        asking = true
        await rest()
        await click("취소")
        expect(!asking && done.isEmpty, "되묻는 줄에서 취소")
        asking = true
        await rest()
        await click("지우기")
        expect(!asking && done == ["지우기"], "되묻는 줄에서 지우기 \(done)")
    }

    private func picks() async {
        await click("자료")
        expect(part == "자료", "구획 고르기")
        await click("셋째 줄")
        expect(row == 3, "줄 고르기")
        await click("조용히")
        expect(quiet, "켜고 끄는 줄")
    }

    private func finds() async {
        await click("찾기 시작")
        await key(0, "a")
        expect(finding && word == "a", "단추로 찾기 칸에 초점을 주고 바로 침 \(word)")
        await click(CGPoint(x: 600, y: 330))
        expect(find("받아 둔 파일") != nil, "찾기 칸이 화면을 밀지 않음")
    }

    private func undoing() async {
        done = []
        toasts.show("보관했어요") { self.done.append("되돌림") }
        await rest()
        await click("되돌리기")
        expect(done == ["되돌림"] && find("되돌리기") == nil, "되돌리기를 누르면 되돌리고 사라짐 \(done)")
        toasts.show("보관했어요") {}
        try? await Task.sleep(for: .seconds(6.5))
        expect(find("되돌리기") != nil, "6.5초까지는 되돌릴 수 있음")
        try? await Task.sleep(for: .seconds(1.2))
        expect(find("되돌리기") == nil, "7초가 지나면 사라짐")
    }

    private func following() async {
        expect(seen(1) && seen(3), "짧은 대화는 위에서부터 다 보임")
        lines = 40
        await rest()
        expect(seen(40), "지난 대화가 들어오면 맨 아래를 보임")
        lines += 5
        await rest()
        expect(seen(45), "맨 아래를 보고 있으면 글이 늘어도 맨 아래에 머묾")
        wheel(at: CGPoint(x: 700, y: 480), up: 300)
        await rest()
        let before = spots[20]
        expect(seen(20) && !seen(45), "굴려 올림")
        lines += 5
        await rest()
        expect(spots[20] == before && !seen(50), "위를 읽고 있으면 글이 늘어도 그대로")
        await click(CGPoint(x: 578, y: 556))
        await rest()
        expect(seen(50), "내려가기 단추를 누르면 맨 아래로")
    }

    /// 대화의 그 줄이 보이는 자리에 있다. 대화는 창의 아래쪽에 있다.
    private func seen(_ line: Int) -> Bool { spots[line].map { $0 > 310 && $0 < 590 } ?? false }

    private func split() async {
        let start = width
        await drag(from: CGPoint(x: start, y: 300), by: 60)
        expect(abs(width - start - 60) <= 1, "끈 만큼 넓어짐 \(start) → \(width)")
        expect(abs(UserDefaults.standard.double(forKey: "split.press") - width) <= 1, "너비를 기억함")
        await drag(from: CGPoint(x: width, y: 300), by: 400)
        expect(width == 380, "정한 너비에서 멈춤 \(width)")
        await click(CGPoint(x: width, y: 300), times: 2)
        expect(width == start, "두 번 누르면 처음 너비로 \(width)")
        UserDefaults.standard.removeObject(forKey: "split.press")
    }

    fileprivate func expect(_ ok: Bool, _ what: String) {
        print(ok ? "됨  \(what)" : "틀림 \(what)")
        if !ok { failures += 1 }
    }

    fileprivate func rest() async { try? await Task.sleep(for: .milliseconds(450)) }
}

/// 찾고 누르기.
private extension PressBench {
    /// 창에 보이는 글의 가운데. 왼쪽 위에서 잰다. 읽을 때 띄어쓰기가 빠지는 일이 있어 띄어쓰기는 보지 않는다.
    func find(_ name: String) -> CGPoint? {
        guard let picture = photo() else { return nil }
        let reader = VNRecognizeTextRequest()
        reader.recognitionLanguages = ["ko-KR"]
        reader.usesLanguageCorrection = false
        try? VNImageRequestHandler(cgImage: picture).perform([reader])
        let pattern = name.filter { $0 != " " }.map(String.init).joined(separator: " ?")
        let boxes = (reader.results ?? []).compactMap { seen -> CGRect? in
            guard let text = seen.topCandidates(1).first, let part = text.string.range(of: pattern, options: .regularExpression) else { return nil }
            return try? text.boundingBox(for: part)?.boundingBox
        }
        let size = window.frame.size
        return boxes.last.map { CGPoint(x: $0.midX * size.width, y: (1 - $0.midY) * size.height) }
    }

    func photo() -> CGImage? {
        let file = FileManager.default.temporaryDirectory.appending(path: "plop-press.png")
        let camera = Process()
        camera.executableURL = URL(filePath: "/usr/sbin/screencapture")
        camera.arguments = ["-o", "-x", "-l", "\(window.windowNumber)", file.path]
        try? camera.run()
        camera.waitUntilExit()
        defer { try? FileManager.default.removeItem(at: file) }
        return NSImage(contentsOf: file)?.cgImage(forProposedRect: nil, context: nil, hints: nil)
    }

    func click(_ name: String) async {
        guard let spot = find(name) else { return expect(false, "보이는 글 찾기: \(name)") }
        await click(spot)
    }

    /// 자리는 왼쪽 위에서 잰다.
    func click(_ spot: CGPoint, times: Int = 1) async {
        for time in 1...times {
            send(.leftMouseDown, spot, time)
            send(.leftMouseUp, spot, time)
        }
        await rest()
    }

    func drag(from spot: CGPoint, by far: CGFloat) async {
        send(.leftMouseDown, spot)
        for step in 1...10 {
            send(.leftMouseDragged, CGPoint(x: spot.x + far * CGFloat(step) / 10, y: spot.y))
            try? await Task.sleep(for: .milliseconds(16))
        }
        send(.leftMouseUp, CGPoint(x: spot.x + far, y: spot.y))
        await rest()
    }

    func send(_ type: NSEvent.EventType, _ spot: CGPoint, _ clicks: Int = 1) {
        guard let event = NSEvent.mouseEvent(
            with: type, location: CGPoint(x: spot.x, y: window.frame.height - spot.y), modifierFlags: [],
            timestamp: ProcessInfo.processInfo.systemUptime, windowNumber: window.windowNumber, context: nil,
            eventNumber: 0, clickCount: clicks, pressure: type == .leftMouseUp ? 0 : 1
        ) else { return }
        NSApp.postEvent(event, atStart: false)
    }

    func wheel(at spot: CGPoint, up far: Int32) {
        guard let turn = CGEvent(scrollWheelEvent2Source: nil, units: .pixel, wheelCount: 1, wheel1: far, wheel2: 0, wheel3: 0) else { return }
        // 화면의 자리는 왼쪽 위에서 잰다. 창은 화면의 왼쪽 아래에 있다
        turn.location = CGPoint(x: window.frame.minX + spot.x, y: (NSScreen.screens.first?.frame.height ?? 0) - window.frame.maxY + spot.y)
        if let event = NSEvent(cgEvent: turn) { window.sendEvent(event) }
    }

    func key(_ code: UInt16, _ letters: String) async {
        guard let event = NSEvent.keyEvent(
            with: .keyDown, location: .zero, modifierFlags: [], timestamp: ProcessInfo.processInfo.systemUptime,
            windowNumber: window.windowNumber, context: nil, characters: letters, charactersIgnoringModifiers: letters,
            isARepeat: false, keyCode: code
        ) else { return }
        NSApp.postEvent(event, atStart: false)
        await rest()
    }
}

struct PressView: View {
    @State private var bench = PressBench()

    var body: some View {
        Split("press", width: 260, range: 220...380) {
            side.onGeometryChange(for: CGFloat.self) { $0.size.width } action: { bench.width = $0 }
        } main: {
            VStack(alignment: .leading, spacing: Space.large) {
                GlassButton("더 보기", .dots) { bench.open = true }.popup($bench.open) { menu }
                Chooser($bench.part, [Choice("대화", "대화"), Choice("자료", "자료", count: 3)])
                Rows {
                    Row("받아 둔 파일", note: "1.2GB").confirm($bench.asking, "되돌릴 수 없어요", yes: "지우기") { bench.done.append("지우기") }
                    SwitchRow("조용히", $bench.quiet)
                }
                Field($bench.word, "찾기", .search, focus: $bench.finding)
                GlassButton("찾기 시작") { bench.finding = true }
                ScrollView {
                    VStack(alignment: .leading) { ForEach(1...bench.lines, id: \.self) { line($0) } }
                        .frame(maxWidth: .infinity, alignment: .leading)
                }
                .toBottom($bench.place)
            }
            .padding(Space.large)
            .toasts(bench.toasts)
        }
        .background(Tone.page)
        .groundwork()
        .task {
            guard let window = NSApp.windows.first else { return }
            await bench.run(in: window)
            fflush(stdout)
            exit(bench.failures == 0 ? 0 : 1)
        }
    }

    private func line(_ number: Int) -> some View {
        Text("\(number)번째 줄").type(.body)
            .onGeometryChange(for: CGFloat.self) { $0.frame(in: .global).midY } action: { bench.spots[number] = $0 }
    }

    private var side: some View {
        VStack(spacing: 0) {
            ForEach([(1, "첫 줄"), (2, "둘째 줄"), (3, "셋째 줄")], id: \.0) { row, name in
                Row(name, mark: Mark.none, chosen: bench.row == row) { bench.row = row }
            }
        }
        .dropSelection()
        .padding(Space.small)
        .frame(maxHeight: .infinity, alignment: .top)
    }

    private var menu: some View {
        MenuList(
            [MenuItem("고정", .pin) { bench.done.append("고정") }, MenuItem("이름 바꾸기", .rename) { bench.done.append("이름 바꾸기") }],
            [MenuItem("모두 지우기", .trash, again: "되돌릴 수 없어요") { bench.done.append("모두 지우기") }]
        )
    }
}
#endif
