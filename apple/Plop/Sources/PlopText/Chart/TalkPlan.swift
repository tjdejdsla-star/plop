import SwiftUI

/// 주고받는 차례의 자리: 사람마다 세로줄 하나, 말은 위에서 아래로.
nonisolated struct TalkPlan {
    private let em, line, wrap: CGFloat
    private let face: Face
    /// 사람마다 세로줄의 자리
    private var x: [CGFloat] = [0]
    private var y: CGFloat = 0
    private var out = ChartPlan()

    static func make(_ talk: Chart.Talk, wrap: CGFloat, setting: Setting) -> ChartPlan {
        var plan = TalkPlan(wrap: wrap, setting: setting)
        return plan.lay(talk, setting)
    }

    private init(wrap: CGFloat, setting: Setting) {
        em = setting.table
        face = setting.face(setting.small + 1)
        line = (face.size * 1.42).rounded()
        self.wrap = wrap
    }

    private func size(_ text: String) -> CGSize { text.isEmpty ? .zero : Setting.size(text, face, line: line, within: wrap) }

    private mutating func lay(_ talk: Chart.Talk, _ setting: Setting) -> ChartPlan {
        let heads = talk.people.map { Setting.size($0, setting.face(em, .medium), line: setting.tableLine, within: wrap) }
        let right = spread(talk, heads), tall = (heads.map(\.height).max() ?? 0) + em * 0.9
        for (i, h) in heads.enumerated() {
            out.boxes.append(.init(rect: CGRect(x: x[i] - h.width / 2 - em * 0.9, y: 0, width: h.width + em * 1.8, height: tall), text: talk.people[i], shape: .box))
        }
        y = tall + em * 0.9
        for step in talk.steps {
            switch step {
            case .say(let from, let to, let text, let dashed): say(from, to, text, dashed)
            case .note(let over, let text): note(over, text)
            case .part(let name): part(name)
            }
        }
        // 사람마다 내려가는 줄은 맨 뒤에 깔린다
        out.wires = x.map { .init(points: [CGPoint(x: $0, y: tall), CGPoint(x: $0, y: y)], stroke: .hidden, arrow: false) } + out.wires
        let last = x.last ?? 0
        if right > 0 { out.wires.append(.init(points: [CGPoint(x: last + right, y: 0), CGPoint(x: last + right, y: 0)], stroke: .hidden, arrow: false)) }
        out.close()
        return out
    }

    /// 이름과 말이 들어갈 만큼 사람 사이를 벌린다. 맨 오른쪽 사람이 혼잣말을 하면 그 오른쪽에 더 둘 폭을 돌려준다.
    private mutating func spread(_ talk: Chart.Talk, _ heads: [CGSize]) -> CGFloat {
        var gaps = zip(heads, heads.dropFirst()).map { ($0.width + $1.width) / 2 + em * 2.8 }, right: CGFloat = 0
        for step in talk.steps {
            guard case .say(let from, let to, let text, _) = step else { continue }
            let need = size(text).width + em * 1.8, a = min(from, to), b = max(from, to)
            if a == b {
                if a < gaps.count { gaps[a] = max(gaps[a], need + em * 1.6) } else { right = max(right, need + em * 1.6) }
            } else {
                let have = gaps[a..<b].reduce(0, +)
                if have < need { for i in a..<b { gaps[i] += (need - have) / CGFloat(b - a) } }
            }
        }
        for g in gaps { x.append((x.last ?? 0) + g) }
        return right
    }

    private mutating func say(_ from: Int, _ to: Int, _ text: String, _ dashed: Bool) {
        let s = size(text), a = x[from], b = x[to]
        if !text.isEmpty {
            let left = from == to ? a + em * 1.9 : (a + b - s.width) / 2 - 3
            out.labels.append(.init(rect: CGRect(x: left, y: y, width: s.width + 6, height: s.height), text: text))
        }
        if from == to {
            let low = y + max(s.height, em * 1.3)
            out.wires.append(.init(points: [CGPoint(x: a, y: y + 4), CGPoint(x: a + em * 1.5, y: y + 4), CGPoint(x: a + em * 1.5, y: low), CGPoint(x: a + 1, y: low)], stroke: dashed ? .dotted : .plain))
            y = low + em * 1.1
        } else {
            y += s.height + em * 0.35
            out.wires.append(.init(points: [CGPoint(x: a, y: y), CGPoint(x: b + (b > a ? -1 : 1), y: y)], stroke: dashed ? .dotted : .plain))
            y += em * 1.15
        }
    }

    private mutating func note(_ over: [Int], _ text: String) {
        let s = size(text), a = over.map { x[$0] }.min() ?? 0, b = over.map { x[$0] }.max() ?? 0
        let w = max(s.width + em * 1.4, b - a + em * 2), h = s.height + em * 0.8
        out.labels.append(.init(rect: CGRect(x: (a + b - w) / 2, y: y, width: w, height: h), text: text, role: .note))
        y += h + em * 1.1
    }

    private mutating func part(_ name: String) {
        let s = size(name), middle = (x[0] + (x.last ?? 0)) / 2
        out.labels.append(.init(rect: CGRect(x: middle - s.width / 2 - em * 0.6, y: y, width: s.width + em * 1.2, height: s.height + 6), text: name, role: .part))
        y += s.height + em * 1.2
    }
}
