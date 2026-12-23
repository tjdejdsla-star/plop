import PlopDesign
import QuartzCore
import SwiftUI

extension Term {
    /// 줄마다 층 하나. 바뀐 줄의 그림만 갈아 끼우고, 굴릴 때는 층을 옮기기만 한다.
    /// 두 기기의 글 상자가 이것을 품고, 어디를 보고 있는지(`want`)만 알려 준다.
    final class Pane {
        let console: Console
        let root = CALayer()
        private let marks = CALayer()
        private let caret = CALayer()
        private let making = CALayer()
        private var rows: [Int: (layer: CALayer, stamp: Int, tile: Tile)] = [:]
        private var idle: [CALayer] = []
        private var back: [Tile] = []
        private var (isBusy, isAgain) = (false, false)

        private(set) var frame = Frame()
        private(set) var measure: Measure
        var face: Face { didSet { if face != oldValue { restart() } } }
        /// 글이 놓이는 첫 자리.
        var origin = CGPoint(x: Space.medium, y: Space.small)
        var isFocused = false {
            didSet {
                placeCaret()
                refresh()
            }
        }
        var chosen: Span? { didSet { if chosen != oldValue { placeMarks() } } }
        var found: [Span] = [] { didSet { placeMarks() } }
        var foundAt = 0 { didSet { placeMarks() } }
        var hovered: Span? { didSet { if hovered != oldValue { placeMarks() } } }

        var want: () -> Want = { .tail(24) }
        /// 새 장이 왔다. 되감는 길이와 자리를 맞춘다. 층을 옮기기 전에 부른다.
        var placed: (_ old: Frame, _ new: Frame) -> Void = { _, _ in }

        init(_ console: Console, _ face: Face) {
            (self.console, self.face) = (console, face)
            measure = Measure(face)
            for layer in [root, marks, caret, making] {
                layer.actions = Self.still
                layer.anchorPoint = .zero
            }
            for layer in [marks, caret, making] { root.addSublayer(layer) }
            (marks.zPosition, caret.zPosition, making.zPosition) = (1, 2, 3)
            making.isHidden = true
        }

        /// 층이 저절로 스르륵 움직이지 않게.
        private static let still: [String: any CAAction] = Dictionary(
            uniqueKeysWithValues: ["contents", "position", "bounds", "hidden", "sublayers", "opacity", "backgroundColor", "onOrderIn", "onOrderOut"].map { ($0, NSNull()) })

        // MARK: 그리기

        private func restart() {
            measure = Measure(face)
            for line in Array(rows.keys) { drop(line) }
            back = []
            refresh()
        }

        /// 달라졌을 때 부른다. 그리는 가운데 또 부르면 끝난 뒤 한 번 더 그린다.
        func refresh() {
            guard !isBusy else {
                isAgain = true
                return
            }
            isBusy = true
            Task {
                repeat {
                    isAgain = false
                    let began = ContinuousClock.now
                    let spent = back
                    back = []
                    let face = face
                    let picture = await console.draw(want(), have: rows.mapValues(\.stamp), face, back: spent)
                    if face == self.face { show(picture) }
                    // 화면이 바뀌는 것보다 자주 그려도 보이지 않는다
                    if isAgain { try? await Task.sleep(until: began + .milliseconds(8)) }
                } while isAgain
                isBusy = false
            }
        }

        private func show(_ picture: Picture) {
            CATransaction.begin()
            CATransaction.setDisableActions(true)
            let old = frame
            frame = picture.frame
            if old.columns != frame.columns { for line in Array(rows.keys) where picture.rows.contains(where: { $0.line == line }) { drop(line) } }
            for row in picture.rows { put(row) }
            for line in Array(rows.keys) where picture.stamps[line] == nil { drop(line) }
            placed(old, frame)
            for (line, row) in rows { row.layer.position = point(line, 0) }
            caret.contents = picture.cursor?.surface
            placeCaret()
            placeMarks()
            CATransaction.commit()
        }

        private func put(_ row: Picture.Row) {
            let layer = rows[row.line]?.layer ?? idle.popLast() ?? fresh()
            if let old = rows[row.line] { back.append(old.tile) }
            layer.contents = row.tile.surface
            layer.bounds = CGRect(x: 0, y: 0, width: measure.width * CGFloat(row.tile.columns), height: measure.height)
            layer.isHidden = false
            rows[row.line] = (layer, row.stamp, row.tile)
        }

        private func fresh() -> CALayer {
            let layer = CALayer()
            layer.actions = Self.still
            layer.anchorPoint = .zero
            layer.isOpaque = true
            layer.contentsScale = face.scale
            layer.magnificationFilter = .nearest
            root.addSublayer(layer)
            return layer
        }

        private func drop(_ line: Int) {
            guard let row = rows.removeValue(forKey: line) else { return }
            row.layer.isHidden = true
            row.layer.contents = nil
            back.append(row.tile)
            idle.append(row.layer)
        }

        // MARK: 자리

        func point(_ line: Int, _ x: Int) -> CGPoint {
            CGPoint(x: origin.x + CGFloat(x) * measure.width, y: origin.y + CGFloat(line - frame.oldest) * measure.height)
        }

        func rect(_ line: Int, _ range: Range<Int>) -> CGRect {
            CGRect(origin: point(line, range.lowerBound), size: CGSize(width: CGFloat(range.count) * measure.width, height: measure.height))
        }

        func spot(at point: CGPoint) -> Spot {
            let line = frame.oldest + Int(((point.y - origin.y) / measure.height).rounded(.down))
            let x = Int(((point.x - origin.x) / measure.width).rounded(.down))
            return Spot(line: min(max(line, frame.oldest), max(frame.end - 1, frame.oldest)), x: min(max(x, 0), max(frame.columns - 1, 0)))
        }

        /// 이 크기에 들어가는 칸과 줄.
        func room(_ size: CGSize) -> (columns: Int, rows: Int) {
            let (width, height) = (size.width - origin.x * 2, size.height - origin.y * 2)
            return (max(20, Int(width / measure.width)), max(5, Int(height / measure.height)))
        }

        /// 줄 모두를 담는 높이.
        var height: CGFloat { origin.y * 2 + CGFloat(frame.count) * measure.height }

        /// 창에 담을 때의 높이. 줄로 나누어떨어지지 않는 나머지를 아래에 두어, 맨 아래를 볼 때 맨 윗줄이 잘리지 않는다.
        func room(in window: CGFloat) -> CGFloat {
            guard height > window else { return window }
            return height + (window - origin.y * 2).truncatingRemainder(dividingBy: measure.height)
        }

        // MARK: 커서와 짜 맞추는 글자

        var cursorRect: CGRect { rect(frame.cursor.line, frame.cursor.x..<frame.cursor.x + 1) }

        private func placeCaret() {
            let box = cursorRect
            caret.isHidden = !frame.modes.shows || !making.isHidden || frame.columns == 0
            caret.contentsGravity = .topLeft
            caret.contentsScale = face.scale
            let width = CGFloat((caret.contents as? IOSurface).map { $0.width } ?? 0) / face.scale
            let ink = cg(Tone.strong)
            let isBlock = frame.caret == .block
            caret.frame = switch frame.caret {
            case .block: CGRect(origin: box.origin, size: CGSize(width: max(width, box.width), height: box.height))
            case .line: CGRect(x: box.minX, y: box.maxY - 2, width: box.width, height: 2)
            case .bar: CGRect(x: box.minX, y: box.minY, width: 2, height: box.height)
            }
            // 다른 곳에 쓰는 동안은 테두리만
            if isBlock, !isFocused { caret.contents = nil }
            caret.backgroundColor = isBlock ? nil : ink
            caret.borderColor = ink
            caret.borderWidth = isBlock && !isFocused ? 1 : 0
        }

        /// 한글처럼 아직 짜 맞추는 글자를 커서 자리에 보인다. 비우면 치운다.
        func make(_ word: String) {
            guard !word.isEmpty else {
                making.isHidden = true
                making.contents = nil
                placeCaret()
                return
            }
            Task {
                guard let tile = await console.paint(word, face) else { return }
                CATransaction.begin()
                CATransaction.setDisableActions(true)
                making.contents = tile.surface
                making.frame = rect(frame.cursor.line, frame.cursor.x..<frame.cursor.x + tile.columns)
                making.isHidden = false
                placeCaret()
                CATransaction.commit()
            }
        }

        // MARK: 고른 자리와 찾은 자리

        private func placeMarks() {
            var plates: [(CGRect, CGColor)] = []
            let lines = rows.keys
            func add(_ span: Span, _ color: CGColor, thin: Bool = false) {
                for line in lines {
                    guard let range = span.columns(on: line, of: frame.columns) else { continue }
                    var box = rect(line, range)
                    if thin { box = CGRect(x: box.minX, y: box.maxY - 1.5, width: box.width, height: 1) }
                    plates.append((box, color))
                }
            }
            if let first = lines.min(), let last = lines.max() {
                let (dim, lit) = (cg(Tone.strong.opacity(0.16)), cg(Tone.strong.opacity(0.42)))
                for (i, span) in found.enumerated() where span.to.line >= first && span.from.line <= last { add(span, i == foundAt ? lit : dim) }
            }
            if let hovered { add(hovered, cg(Tone.strong), thin: true) }
            if let chosen { add(chosen, cg(Tone.strong.opacity(0.22))) }
            while marks.sublayers?.count ?? 0 < plates.count {
                let layer = CALayer()
                layer.actions = Self.still
                marks.addSublayer(layer)
            }
            for (i, layer) in (marks.sublayers ?? []).enumerated() {
                layer.isHidden = i >= plates.count
                if i < plates.count { (layer.frame, layer.backgroundColor) = plates[i] }
            }
        }

        /// 층의 색은 밝음과 어두움을 스스로 따르지 않으므로 지금 모습으로 골라 준다.
        private func cg(_ color: Color) -> CGColor {
            var look = EnvironmentValues()
            look.colorScheme = face.isDark ? .dark : .light
            return color.resolve(in: look).cgColor
        }
    }
}
