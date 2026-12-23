import PlopData
import PlopStore
import PlopText
import SwiftUI

extension Term {
    /// 열어 놓고 보는 터미널 하나. 나오는 글을 듣고, 친 것을 보내고, 고르고 찾는 일을 맡는다.
    @Observable final class Session {
        let id: String
        private(set) var isOver = false
        /// 첫 글이 그려졌나. 그 전에는 뼈대를 보인다.
        private(set) var isReady = false
        /// 붙여 넣기 전에 물어보는 여러 줄의 글.
        var asking: String?
        /// 아이폰의 글쇠 줄에서 눌러 둔 Control. 다음 글자 하나에만 붙는다.
        var control = false
        var finding: String? { didSet { if finding != oldValue { look() } } }
        private(set) var isTyping = false
        private(set) var matches = 0
        private(set) var matchAt = 0
        /// 화면 읽기에 들려줄 지금 화면.
        @ObservationIgnored private(set) var spoken = ""

        @ObservationIgnored let pane: Pane
        /// 맨 끝으로 내려간다. 그 줄이 보이게 옮긴다. 글 상자가 채워 준다.
        @ObservationIgnored var toEnd: () -> Void = {}
        @ObservationIgnored var reveal: (Int) -> Void = { _ in }
        /// 아이폰의 글자판을 올리고 내린다.
        @ObservationIgnored var setTyping: (Bool) -> Void = { _ in }
        @ObservationIgnored var openURL: (URL) -> Void = { _ in }
        @ObservationIgnored private let files: Files
        @ObservationIgnored private var size = (columns: 0, rows: 0)
        @ObservationIgnored private var sizing: Task<Void, Never>?
        @ObservationIgnored private var seeking: Task<Void, Never>?
        @ObservationIgnored private var telling: Task<Void, Never>?
        private var console: Console { pane.console }

        init(_ id: String, _ files: Files, _ face: Face) {
            (self.id, self.files) = (id, files)
            pane = Pane(Console(), face)
        }

        // MARK: 듣기

        /// 보이는 동안 듣는다. 다시 보이면 처음부터 새로 받아, 놓친 것이 없다.
        func listen() async {
            // 자리의 크기가 정해진 다음에 읽어야 줄이 제대로 나뉜다
            while size.columns == 0, !Task.isCancelled { try? await Task.sleep(for: .milliseconds(16)) }
            var (at, isPast) = (0, !isNew)
            var isFirst = true
            for await output in files.output(of: id) {
                let answers = await console.hear(output.data, afresh: isFirst || output.base > at, sized: output.size, then: output.isLast ? .init(columns: size.columns, rows: size.rows) : nil)
                // 지난 글에 섞인 물음에 이제 와서 답하면 그 답이 명령으로 쳐진다
                if !isPast, !answers.isEmpty { files.type(answers, in: id) }
                isPast = isPast && !output.isLast
                (at, isFirst) = (output.next, false)
                if !output.isAlive { isOver = true }
                await draw()
            }
            if !Task.isCancelled { isOver = true }
            isReady = true
        }

        /// 방금 연 터미널인가.
        var isNew: Bool {
            files.terminals.value?.first { $0.id == id }?.started.map { abs($0.timeIntervalSinceNow) < 4 } ?? false
        }

        private func draw() async {
            // 앱이 한 장을 다 그릴 때까지 기다린다. 끝 표시가 오지 않아도 오래 멈추지는 않는다
            if await console.holds { try? await Task.sleep(for: .milliseconds(30)) }
            pane.refresh()
            isReady = true
            telling?.cancel()
            telling = Task {
                try? await Task.sleep(for: .milliseconds(300))
                if !Task.isCancelled { spoken = await console.spoken() }
            }
        }

        // MARK: 크기

        func fit(_ view: CGSize) {
            let new = pane.room(view)
            guard view.width > 1, view.height > 1, new != size else { return }
            let isFirst = size.columns == 0
            size = new
            sizing?.cancel()
            sizing = Task {
                // 창을 끄는 동안 셸이 줄마다 다시 그리지 않게 멈춘 뒤에 알린다
                if !isFirst { try? await Task.sleep(for: .milliseconds(80)) }
                guard !Task.isCancelled else { return }
                await console.resize(new.columns, new.rows)
                files.resize(id, columns: new.columns, rows: new.rows)
                pane.refresh()
            }
        }

        /// 다른 기기가 바꿔 놓은 크기를 이 화면에 맞춘다.
        func claim() { if size.columns > 0, !isOver { files.resize(id, columns: size.columns, rows: size.rows) } }

        // MARK: 치기

        func type(_ words: String) {
            guard !isOver, !words.isEmpty else { return }
            pane.chosen = nil
            toEnd()
            if control, let first = words.first {
                control = false
                files.type((Term.control(Term.latin(first)) ?? String(first)) + words.dropFirst(), in: id)
            } else {
                files.type(words, in: id)
            }
        }

        func press(_ key: Key, _ mods: Mods = []) {
            let mods = control ? mods.union(.control) : mods
            control = false
            type(Term.bytes(key, mods, in: pane.frame.modes))
        }

        /// 앱이 마우스를 듣고 있으면 보내고 참을 준다.
        @discardableResult
        func mouse(_ mouse: Mouse, at point: CGPoint, _ mods: Mods = []) -> Bool {
            let spot = pane.spot(at: point)
            guard !isOver, let bytes = Term.bytes(mouse, x: spot.x, y: max(0, spot.line - pane.frame.base), mods, in: pane.frame.modes) else { return false }
            files.type(bytes, in: id)
            return true
        }

        /// 되감을 것이 없는 화면에서 굴리면 앱에게 알린다. 듣지 않는 앱에는 화살표로.
        func wheel(_ lines: Int, at point: CGPoint) {
            guard lines != 0 else { return }
            for _ in 0..<min(abs(lines), 10) where !mouse(lines < 0 ? .wheelUp : .wheelDown, at: point) {
                files.type(Term.bytes(lines < 0 ? .up : .down, in: pane.frame.modes), in: id)
            }
        }

        var listensToWheel: Bool { pane.frame.modes.isOther || pane.frame.modes.mouse != .none }

        func focus(_ on: Bool) {
            (pane.isFocused, isTyping) = (on, on)
            if on { claim() }
            if pane.frame.modes.focus, !isOver { files.type(on ? "\u{1B}[I" : "\u{1B}[O", in: id) }
        }

        // MARK: 복사와 붙이기

        /// 여러 줄이면 바로 돌아가 버릴 수 있어 먼저 묻는다.
        func paste(_ words: String) {
            if words.trimmingCharacters(in: .newlines).contains(where: \.isNewline) { asking = words } else { type(Term.paste(words, in: pane.frame.modes)) }
        }

        func agree() {
            guard let words = asking else { return }
            asking = nil
            type(Term.paste(words, in: pane.frame.modes))
        }

        func copy() {
            guard let span = pane.chosen else { return }
            Task { Sender.copy(await console.text(span)) }
        }

        func chooseAll() { Task { pane.chosen = await console.everything() } }

        // MARK: 찾기

        private func look() {
            seeking?.cancel()
            guard let word = finding, !word.isEmpty else {
                (pane.found, matches, matchAt) = ([], 0, 0)
                return
            }
            seeking = Task {
                try? await Task.sleep(for: .milliseconds(120))
                guard !Task.isCancelled else { return }
                let found = await console.find(word)
                guard !Task.isCancelled else { return }
                (pane.found, matches) = (found, found.count)
                step(to: found.count - 1)
            }
        }

        /// 다음 것과 앞의 것. 끝에서는 처음으로 돈다.
        func step(_ by: Int) { if matches > 0 { step(to: (matchAt + by + matches) % matches) } }

        private func step(to at: Int) {
            guard pane.found.indices.contains(at) else { return }
            (matchAt, pane.foundAt) = (at, at)
            reveal(pane.found[at].from.line)
        }
    }
}
