// 눈으로는 알기 어려운 것을 스스로 살핀다: 한글 조합이 끊기지 않는지, 긴 글에서도 치는 것이 빠른지, 붙여 넣은 그림이 넘어오는지, 움직임이 제때 멈추는지.
// tools/shot.sh check 로 돌린다.
@testable import PlopDesign
import SwiftUI

#if os(macOS)
typealias TextBox = NSTextView
typealias Tree = NSView
#else
typealias TextBox = UITextView
typealias Tree = UIView
#endif

@Observable final class CheckBench {
    var text = ""
    /// 글과 상관없는 다른 것이 바뀌어 화면이 다시 그려지는 일을 흉내 낸다.
    var noise = 0
    var sent = 0
    var pasted: [Pasted] = []
    var moving = false
    var covered = false
    var lines = 3
    var place = ScrollPosition()
    /// 대화의 줄마다 창에서의 자리와, 그 아래를 가리는 입력칸의 자리.
    @ObservationIgnored var spots: [Int: CGFloat] = [:]
    @ObservationIgnored var edge: CGFloat = 0
    /// 그린 장 수. 바뀌어도 화면을 다시 그리게 하지 않는다.
    @ObservationIgnored var drawn = 0
    @ObservationIgnored var turnFocus: (Bool) -> Void = { _ in }
    private(set) var failures = 0

    func expect(_ ok: Bool, _ what: String) {
        print(ok ? "됨  \(what)" : "틀림 \(what)")
        if !ok { failures += 1 }
    }

    /// 화면이 두어 번 다시 그려질 때까지 기다린다.
    func settle() async {
        for _ in 0..<3 {
            noise += 1
            try? await Task.sleep(for: .milliseconds(40))
        }
    }

    func run(in root: Tree) async {
        let missing = Icon.allCases.filter { !$0.rawValue.hasPrefix("own.") && !hasSymbol($0.rawValue) }
        expect(missing.isEmpty, "모든 그림이 이 기기에 있음 \(missing)")
        await settle()
        guard let box = find(in: root) else { return expect(false, "글 상자를 찾음") }
        await focusing(box)
        await talking()
        await growing(box)
        await composing(box)
        await outside(box)
        await pasting(box)
        await speed(box)
        await frames(box)
        print(failures == 0 ? "모두 됨" : "틀린 것 \(failures)개")
    }

    private func focusing(_ box: TextBox) async {
        expect(hasFocus(box), "처음부터 정해 둔 초점이 들어옴")
        turnFocus(false)
        await settle()
        expect(!hasFocus(box), "바깥에서 초점을 거둠")
        turnFocus(true)
        await settle()
        expect(hasFocus(box), "바깥에서 다시 초점을 줌")
    }

    private func talking() async {
        expect(seen(1) && seen(3), "짧은 대화는 위에서부터 다 보임")
        lines = 80
        await pause(0.5)
        expect(seen(80), "지난 대화가 들어오면 맨 아래를 보임")
        lines = 83
        await pause(0.5)
        expect(seen(83), "맨 아래를 보고 있으면 글이 늘어도 맨 아래에 머묾")
        #if os(iOS)
        turnFocus(false)
        await pause(1)
        expect(seen(83), "글자판이 내려가도 맨 아래에 머묾")
        turnFocus(true)
        await pause(1)
        expect(seen(83), "글자판이 올라와도 맨 아래에 머묾")
        turnFocus(false)
        lines = 24
        await pause(1)
        expect(seen(1) && seen(24), "글자판이 없으면 다 보이는 대화")
        turnFocus(true)
        await pause(1)
        expect(seen(24) && !seen(1), "다 보이던 대화도 글자판이 올라오면 맨 아래를 보임")
        #endif
        lines = 3
        await pause(0.3)
    }

    private func seen(_ line: Int) -> Bool { spots[line].map { $0 > 0 && $0 < edge } ?? false }
    private func pause(_ seconds: Double) async { try? await Task.sleep(for: .seconds(seconds)) }

    private func growing(_ box: TextBox) async {
        var heights: [CGFloat] = []
        for words in ["", "가", "가\n나", "가\n나\n다", "가\n나\n", String(repeating: "가\n", count: 20)] {
            text = words
            await settle()
            heights.append(tall(box))
        }
        print("    빈 칸, 한 줄, 두 줄, 세 줄, 세 줄째가 빈 줄, 스무 줄의 높이:", heights.map { String(format: "%.1f", $0) }.joined(separator: " "))
        // 화면의 점에 맞추느라 반 점까지는 다를 수 있다
        let steps = [heights[2] - heights[1], heights[3] - heights[2]]
        expect(abs(heights[0] - heights[1]) < 0.5, "첫 글자를 쳐도 높이가 그대로")
        expect(abs(steps[0] - steps[1]) < 0.5 && abs(heights[3] - heights[4]) < 0.5, "줄마다 같은 만큼 자람")
        expect(heights[5] < 260, "정한 줄 수에서 멈춤")
        text = ""
        await settle()
    }

    private func composing(_ box: TextBox) async {
        for step in ["ㅎ", "하", "한"] {
            mark(step, in: box)
            await settle()
            expect(isMarked(box) && text == step, "조합하는 동안 화면이 다시 그려져도 \(step) 그대로")
        }
        put("한", in: box)
        await settle()
        expect(!isMarked(box) && text == "한", "조합을 마치면 한 글자")
        for step in ["ㄱ", "그", "글"] { mark(step, in: box) }
        put("글", in: box)
        await settle()
        expect(text == "한글" && words(box) == "한글", "이어서 친 글자가 겹치거나 빠지지 않음")
        #if os(iOS)
        // 아이폰의 한글 글자판은 지우고 다시 넣는 방식이다
        for (index, step) in ["ㄴ", "나", "난"].enumerated() {
            if index > 0 { box.deleteBackward() }
            box.insertText(step)
            await settle()
        }
        expect(text == "한글난" && words(box) == "한글난", "지우고 다시 넣는 글자판에서도 그대로")
        #else
        enter(shift: false, box)
        await settle()
        expect(sent == 1 && !text.contains("\n"), "돌아옴 글쇠는 보내기")
        enter(shift: true, box)
        await settle()
        expect(sent == 1 && text == "한글\n", "shift 와 돌아옴은 줄바꿈")
        #endif
    }

    private func outside(_ box: TextBox) async {
        mark("ㅂ", in: box)
        text = ""
        await settle()
        expect(words(box).isEmpty && !isMarked(box), "조합하는 도중에 비워도 글자가 남지 않음")
        text = "바깥에서 넣은 글"
        await settle()
        expect(words(box) == "바깥에서 넣은 글", "바깥에서 바꾼 글이 들어옴")
        put(" 끝", in: box)
        await settle()
        expect(text == "바깥에서 넣은 글 끝", "커서는 끝에 있음")
    }

    private func pasting(_ box: TextBox) async {
        text = ""
        await settle()
        guard let dot = Data(base64Encoded: "iVBORw0KGgoAAAANSUhEUgAAAAEAAAABCAYAAAAfFcSJAAAADUlEQVR42mNk+M9QDwADhgGAWjR9awAAAABJRU5ErkJggg==") else { return }
        paste(dot, in: box)
        try? await Task.sleep(for: .milliseconds(400))
        if case .image(let data, _)? = pasted.first { expect(!data.isEmpty, "붙여 넣은 그림이 넘어옴") } else { expect(false, "붙여 넣은 그림이 넘어옴") }
        #if os(macOS)
        if case .file(let place)? = pasted.last { expect(place.lastPathComponent == "README", "붙여 넣은 파일이 넘어옴") } else { expect(false, "붙여 넣은 파일이 넘어옴") }
        #endif
        expect(text.isEmpty, "그림을 붙여도 글은 그대로")
    }

    private func speed(_ box: TextBox) async {
        let line = String(repeating: "전시장은 작은 방 두 칸이라 큰 그림은 안쪽 벽에 두는 것이 좋아요. ", count: 6)
        for (count, name) in [(2, "보통 글"), (40, "아주 긴 글")] {
            text = Array(repeating: line, count: count).joined(separator: "\n")
            await settle()
            await typing(box, name)
        }
    }

    /// 이 앱이 셈에 쓴 시간만 재고 그 가운데 값을 본다. 다른 일로 Mac 이 바빠도 흔들리지 않는다.
    private func typing(_ box: TextBox, _ name: String) async {
        var spent: [Double] = []
        for _ in 0..<61 {
            let start = clock_gettime_nsec_np(CLOCK_THREAD_CPUTIME_ID)
            put("가", in: box)
            box.window?.layoutNow()
            spent.append(Double(clock_gettime_nsec_np(CLOCK_THREAD_CPUTIME_ID) - start) / 1_000_000)
            try? await Task.sleep(for: .milliseconds(4))
        }
        spent.sort()
        print(String(format: "    %@ %d자에서 한 글자에 보통 %.1fms, 가장 길 때 %.1fms", name, text.count, spent[30], spent[60]))
        expect(spent[30] < 8, "\(name)에서 한 장(8ms) 안에 끝남")
    }

    private func frames(_ box: TextBox) async {
        moving = true
        let running = await count()
        print("    1초에 그린 장 수: \(running)")
        expect(running >= 50, "움직이는 동안 화면의 박자대로 그림")
        #if os(macOS)
        box.window?.orderOut(nil)
        await settle()
        expect(await count() == 0, "창이 보이지 않으면 한 장도 그리지 않음")
        box.window?.orderFrontRegardless()
        await settle()
        expect(await count() > 0, "창이 다시 보이면 이어서 그림")
        #endif
        covered = true
        await settle()
        expect(await count() == 0, "다른 화면에 덮이면 한 장도 그리지 않음")
        (covered, moving) = (false, false)
        await settle()
        expect(await count() == 0, "멈추면 한 장도 그리지 않음")
    }

    private func count() async -> Int {
        drawn = 0
        try? await Task.sleep(for: .seconds(1))
        return drawn
    }

    private func find(in tree: Tree) -> TextBox? {
        if let box = tree as? TextBox { return box }
        for child in tree.subviews { if let box = find(in: child) { return box } }
        return nil
    }
}

struct CheckView: View {
    @State private var bench = CheckBench()
    @State private var typing = true

    var body: some View {
        ScrollView {
            Text("\(bench.noise)")
            Frames(bench.moving) { time in Tick(time: time) { bench.drawn += 1 } }.environment(\.resting, bench.covered)
            VStack(spacing: 6) { ForEach(1...bench.lines, id: \.self) { line($0) } }.frame(maxWidth: .infinity)
        }
        .toBottom($bench.place)
        .bottomBar {
            Editor($bench.text, "메시지 입력", focus: $typing) { bench.sent += 1 } paste: { bench.pasted += $0 }
                .opacity(bench.noise.isMultiple(of: 2) ? 1 : 0.99)
                .padding()
                .onGeometryChange(for: CGFloat.self) { $0.frame(in: .global).minY } action: { bench.edge = $0 }
        }
        .groundwork()
        .task {
            bench.turnFocus = { typing = $0 }
            if let root = Self.root { await bench.run(in: root) }
            fflush(stdout)
            exit(bench.failures == 0 ? 0 : 1)
        }
    }

    private func line(_ number: Int) -> some View {
        Text("\(number)번째 줄")
            .onGeometryChange(for: CGFloat.self) { $0.frame(in: .global).midY } action: { bench.spots[number] = $0 }
    }

    private static var root: Tree? {
        #if os(macOS)
        NSApp.windows.first?.contentView
        #else
        UIApplication.shared.connectedScenes.compactMap { ($0 as? UIWindowScene)?.windows.first }.first
        #endif
    }
}

private struct Tick: View {
    let time: TimeInterval
    let seen: () -> Void

    var body: some View { Color.clear.frame(height: 1).onChange(of: time) { seen() } }
}

#if os(macOS)
private let nowhere = NSRange(location: NSNotFound, length: 0)

private extension CheckBench {
    func mark(_ step: String, in box: TextBox) {
        box.setMarkedText(step, selectedRange: NSRange(location: 1, length: 0), replacementRange: nowhere)
    }
    func put(_ step: String, in box: TextBox) { box.insertText(step, replacementRange: nowhere) }
    func isMarked(_ box: TextBox) -> Bool { box.hasMarkedText() }
    func hasFocus(_ box: TextBox) -> Bool { box.window?.firstResponder === box }
    func tall(_ box: TextBox) -> CGFloat { box.enclosingScrollView?.frame.height ?? 0 }
    func words(_ box: TextBox) -> String { box.string }
    func hasSymbol(_ name: String) -> Bool { NSImage(systemSymbolName: name, accessibilityDescription: nil) != nil }

    /// 이름을 새로 지은 복사판으로만 살핀다. 쓰고 있는 복사판은 건드리지 않는다.
    func paste(_ image: Data, in box: TextBox) {
        let board = NSPasteboard.withUniqueName()
        board.setData(image, forType: .png)
        expect((box as? EditorView)?.take(from: board) == true, "복사판의 그림을 알아봄")
        board.clearContents()
        board.setString("글", forType: .string)
        board.setData(image, forType: .png)
        expect((box as? EditorView)?.take(from: board) == false, "글이 함께 있으면 글로 봄")
        board.clearContents()
        board.writeObjects([URL(filePath: "/usr/share/dict/README") as NSURL])
        expect((box as? EditorView)?.take(from: board) == true, "복사판의 파일을 알아봄")
        board.releaseGlobally()
    }

    /// 이 앱의 창에만 보내는 글쇠. 다른 앱에는 닿지 않는다.
    func enter(shift: Bool, _ box: TextBox) {
        guard let window = box.window, let key = NSEvent.keyEvent(
            with: .keyDown, location: .zero, modifierFlags: shift ? .shift : [], timestamp: ProcessInfo.processInfo.systemUptime,
            windowNumber: window.windowNumber, context: nil, characters: "\r", charactersIgnoringModifiers: "\r", isARepeat: false, keyCode: 36
        ) else { return }
        NSApp.postEvent(key, atStart: true)
    }
}

private extension NSWindow {
    func layoutNow() { contentView?.layoutSubtreeIfNeeded() }
}
#else
private extension CheckBench {
    func mark(_ step: String, in box: TextBox) { box.setMarkedText(step, selectedRange: NSRange(location: 1, length: 0)) }
    func put(_ step: String, in box: TextBox) {
        if box.markedTextRange != nil { box.setMarkedText(step, selectedRange: NSRange(location: 1, length: 0)); box.unmarkText() } else { box.insertText(step) }
    }
    func isMarked(_ box: TextBox) -> Bool { box.markedTextRange != nil }
    func hasFocus(_ box: TextBox) -> Bool { box.isFirstResponder }
    func tall(_ box: TextBox) -> CGFloat { box.frame.height }
    func words(_ box: TextBox) -> String { box.text }
    func hasSymbol(_ name: String) -> Bool { UIImage(systemName: name) != nil }

    /// 시뮬레이터의 복사판이라 Mac 의 것과 이어지지 않는다.
    func paste(_ image: Data, in box: TextBox) {
        UIPasteboard.general.setData(image, forPasteboardType: "public.png")
        box.paste(nil)
    }
}

private extension UIWindow {
    func layoutNow() { layoutIfNeeded() }
}
#endif
