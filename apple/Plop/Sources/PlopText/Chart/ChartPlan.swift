import SwiftUI

/// 그림의 자리: 상자, 선, 묶음. 그리기 전에 모두 정해 둔다.
nonisolated struct ChartPlan: Equatable, Sendable {
    struct Box: Equatable, Sendable {
        var rect: CGRect
        var text: String
        var shape: Chart.Flow.Shape
    }

    struct Wire: Equatable, Sendable {
        var points: [CGPoint]
        var stroke = Chart.Flow.Stroke.plain
        var arrow = true
    }

    struct Label: Equatable, Sendable {
        enum Role: Sendable { case wire, note, part, group }
        var rect: CGRect
        var text: String
        var role = Role.wire
    }

    var size = CGSize.zero
    var boxes: [Box] = []
    var wires: [Wire] = []
    var labels: [Label] = []
    var frames: [CGRect] = []

    static func make(_ chart: Chart, room: CGFloat, setting: Setting) -> ChartPlan {
        switch chart {
        case .flow(let f):
            var plan = FlowPlan(f, across: f.across, setting: setting).plan()
            // 옆으로 흐르는 그림이 들어가지 않으면 아래로 흐르게 세운다
            if f.across, plan.size.width > room {
                let down = FlowPlan(f, across: false, setting: setting).plan()
                if down.size.width < plan.size.width { plan = down }
            }
            return plan
        case .talk(let t):
            var plan = ChartPlan()
            for wrap in [13.0, 9.0, 6.5] {
                plan = TalkPlan.make(t, wrap: setting.table * wrap, setting: setting)
                if plan.size.width <= room { break }
            }
            return plan
        }
    }

    mutating func shift(_ by: CGPoint) {
        for i in boxes.indices { boxes[i].rect.origin.x += by.x; boxes[i].rect.origin.y += by.y }
        for i in labels.indices { labels[i].rect.origin.x += by.x; labels[i].rect.origin.y += by.y }
        for i in frames.indices { frames[i].origin.x += by.x; frames[i].origin.y += by.y }
        for i in wires.indices { wires[i].points = wires[i].points.map { CGPoint(x: $0.x + by.x, y: $0.y + by.y) } }
    }

    /// 모든 것이 들어가게 옮기고 크기를 정한다.
    mutating func close() {
        var all = (boxes.map(\.rect) + labels.map(\.rect) + frames).reduce(CGRect.null) { $0.union($1) }
        for p in wires.flatMap(\.points) { all = all.union(CGRect(x: p.x - 1, y: p.y - 1, width: 2, height: 2)) }
        guard !all.isNull else { return }
        shift(CGPoint(x: 1 - all.minX, y: 1 - all.minY))
        size = CGSize(width: all.width + 2, height: all.height + 2)
    }
}

/// 상자와 화살표의 자리를 정한다. 화살표를 따라 층을 나누고, 층마다 이웃과 가까운 차례로 늘어놓은 뒤, 이웃의 가운데로 끌어당긴다.
/// 셈은 모두 아래로 흐르는 것으로 하고 옆으로 흐르는 그림은 마지막에 가로세로를 바꾼다.
nonisolated struct FlowPlan {
    private struct Spot {
        /// 진짜 상자의 번호. 층을 건너뛰는 선이 지나가는 자리면 nil.
        var node: Int?
        var layer = 0
        /// 흐름을 가로지르는 폭과 흐름 방향의 길이
        var breadth: CGFloat
        var depth: CGFloat
        var at: CGFloat = 0
    }

    private let flow: Chart.Flow
    private let across: Bool
    private let setting: Setting
    private let em: CGFloat
    private var spots: [Spot] = []
    private var layers: [[Int]] = []
    /// 이웃한 층을 잇는 짧은 선들
    private var links: [(Int, Int)] = []
    /// 화살표마다 지나가는 자리. 거꾸로 가는 화살표는 비어 있다.
    private var routes: [[Int]] = []

    init(_ flow: Chart.Flow, across: Bool, setting: Setting) {
        self.flow = flow
        self.across = across
        self.setting = setting
        em = setting.table
        for (i, node) in flow.nodes.enumerated() {
            let s = Self.size(node, across: across, setting: setting)
            spots.append(Spot(node: i, breadth: across ? s.height : s.width, depth: across ? s.width : s.height))
        }
        rank()
        order()
        place()
    }

    static func size(_ node: Chart.Flow.Node, across: Bool, setting: Setting) -> CGSize {
        let em = setting.table
        let text = Setting.size(node.text, setting.face(em, .medium), line: setting.tableLine, within: em * (across ? 9.5 : 12))
        let side = node.shape == .diamond ? em * 1.5 : node.shape == .box || node.shape == .store ? em * 0.9 : em * 1.15
        return CGSize(width: max(text.width + side * 2, em * 4), height: text.height + em * 1.1)
    }

    // MARK: 층

    private mutating func rank() {
        let n = flow.nodes.count
        var out: [[Int]] = Array(repeating: [], count: n), back = Set<Int>()
        for (i, e) in flow.edges.enumerated() { out[e.from].append(i) }
        // 되돌아가는 화살표를 찾아 층을 정할 때는 없는 것으로 친다
        var state = [Int](repeating: 0, count: n)
        for root in 0..<n where state[root] == 0 {
            var stack = [(root, 0)]
            state[root] = 1
            while let (v, k) = stack.last {
                guard k < out[v].count else { state[v] = 2; stack.removeLast(); continue }
                stack[stack.count - 1].1 += 1
                let e = out[v][k], to = flow.edges[e].to
                if state[to] == 1 { back.insert(e) } else if state[to] == 0 { state[to] = 1; stack.append((to, 0)) }
            }
        }
        var layer = [Int](repeating: 0, count: n)
        for _ in 0..<n {
            var moved = false
            for (i, e) in flow.edges.enumerated() where !back.contains(i) && layer[e.to] < layer[e.from] + 1 {
                layer[e.to] = layer[e.from] + 1
                moved = true
            }
            if !moved { break }
        }
        // 들어오는 화살표가 없는 상자는 처음이 아니라 이어지는 상자의 바로 위에 둔다
        for v in 0..<n where !flow.edges.contains(where: { $0.to == v }) {
            if let next = out[v].filter({ !back.contains($0) }).map({ layer[flow.edges[$0].to] }).min(), next > 0 { layer[v] = next - 1 }
        }
        for v in 0..<n { spots[v].layer = layer[v] }
        route(back)
    }

    private mutating func route(_ back: Set<Int>) {
        for (i, e) in flow.edges.enumerated() {
            guard !back.contains(i), spots[e.to].layer > spots[e.from].layer else { routes.append([]); continue }
            var path = [e.from]
            for l in stride(from: spots[e.from].layer + 1, to: spots[e.to].layer, by: 1) {
                spots.append(Spot(node: nil, layer: l, breadth: em * 0.8, depth: 0))
                path.append(spots.count - 1)
            }
            path.append(e.to)
            links += zip(path, path.dropFirst())
            routes.append(path)
        }
        layers = Array(repeating: [], count: (spots.map(\.layer).max() ?? 0) + 1)
        for i in spots.indices { layers[spots[i].layer].append(i) }
    }

    // MARK: 차례

    /// 이웃의 평균 차례로 늘어놓기를 위아래로 되풀이하며 선이 가장 덜 엇갈린 것을 남긴다.
    private mutating func order() {
        var best = layers, least = crossings(layers)
        for turn in 0..<8 where least > 0 {
            let down = turn % 2 == 0
            for l in down ? Array(layers.indices.dropFirst()) : Array(layers.indices.dropLast().reversed()) {
                let near = layers[down ? l - 1 : l + 1]
                let spot = Dictionary(uniqueKeysWithValues: near.enumerated().map { ($1, Double($0)) })
                var score: [Int: Double] = [:]
                for (k, v) in layers[l].enumerated() {
                    let list = links.compactMap { a, b in down ? (b == v ? spot[a] : nil) : (a == v ? spot[b] : nil) }
                    score[v] = list.isEmpty ? Double(k) : list.reduce(0, +) / Double(list.count)
                }
                layers[l] = layers[l].enumerated().sorted { (score[$0.element] ?? 0, $0.offset) < (score[$1.element] ?? 0, $1.offset) }.map(\.element)
            }
            let now = crossings(layers)
            if now < least { (best, least) = (layers, now) }
        }
        layers = best
    }

    private func crossings(_ layers: [[Int]]) -> Int {
        var at = [Int](repeating: 0, count: spots.count), n = 0
        for l in layers { for (k, v) in l.enumerated() { at[v] = k } }
        for (i, a) in links.enumerated() {
            for b in links[(i + 1)...] where spots[a.0].layer == spots[b.0].layer {
                if (at[a.0] - at[b.0]) * (at[a.1] - at[b.1]) < 0 { n += 1 }
            }
        }
        return n
    }

    // MARK: 자리

    private mutating func place() {
        for l in layers.indices { settle(l) { [spots] v in spots[v].at } }
        for turn in 0..<14 {
            let down = turn % 2 == 0
            for l in down ? Array(layers.indices) : Array(layers.indices.reversed()) {
                settle(l) { [spots, links] v in
                    let near = links.compactMap { a, b in b == v ? spots[a].at : a == v ? spots[b].at : nil }
                    return near.isEmpty ? spots[v].at : near.reduce(0, +) / CGFloat(near.count)
                }
            }
        }
    }

    /// 바라는 자리에 가장 가깝게, 겹치지 않게. 이웃끼리 밀리면 한 무리로 묶어 함께 옮긴다.
    private mutating func settle(_ l: Int, wish: (Int) -> CGFloat) {
        let row = layers[l]
        guard !row.isEmpty else { return }
        var offset: [CGFloat] = [0]
        for (a, b) in zip(row, row.dropFirst()) { offset.append((offset.last ?? 0) + (spots[a].breadth + spots[b].breadth) / 2 + em * (across ? 1.2 : 1.6)) }
        var groups: [(sum: CGFloat, count: Int)] = []
        for (k, v) in row.enumerated() {
            groups.append((wish(v) - offset[k], 1))
            while groups.count > 1, groups[groups.count - 2].sum / CGFloat(groups[groups.count - 2].count) > groups[groups.count - 1].sum / CGFloat(groups[groups.count - 1].count) {
                let last = groups.removeLast()
                groups[groups.count - 1].sum += last.sum
                groups[groups.count - 1].count += last.count
            }
        }
        var k = 0
        for g in groups {
            for _ in 0..<g.count {
                spots[row[k]].at = g.sum / CGFloat(g.count) + offset[k]
                k += 1
            }
        }
    }

    // MARK: 그림으로

    func plan() -> ChartPlan {
        var out = ChartPlan(), top: [CGFloat] = [], y: CGFloat = 0
        let depths = layers.map { $0.map { spots[$0].depth }.max() ?? 0 }
        for l in layers.indices {
            top.append(y)
            y += depths[l] + gap(after: l)
        }
        func center(_ i: Int) -> CGPoint { CGPoint(x: spots[i].at, y: top[spots[i].layer] + depths[spots[i].layer] / 2) }
        var rects: [CGRect] = []
        for i in flow.nodes.indices {
            let c = center(i), s = spots[i]
            rects.append(CGRect(x: c.x - s.breadth / 2, y: c.y - s.depth / 2, width: s.breadth, height: s.depth))
        }
        var far = rects.map(\.maxX).max() ?? 0
        for (i, e) in flow.edges.enumerated() where e.stroke != .hidden {
            var points: [CGPoint]
            if routes[i].isEmpty {
                // 되돌아가는 화살표는 바깥을 돌아간다
                far += em * 1.4
                points = [CGPoint(x: rects[e.from].maxX, y: rects[e.from].midY + 3), CGPoint(x: far, y: rects[e.from].midY + 3), CGPoint(x: far, y: rects[e.to].midY - 3), CGPoint(x: rects[e.to].maxX, y: rects[e.to].midY - 3)]
            } else {
                let path = routes[i]
                points = [CGPoint(x: spots[path[0]].at, y: rects[e.from].maxY)]
                for (a, b) in zip(path, path.dropFirst()) {
                    let bend = top[spots[a].layer] + depths[spots[a].layer] + em * 0.95, to = spots[b].at
                    if abs(to - spots[a].at) > 1 { points += [CGPoint(x: spots[a].at, y: bend), CGPoint(x: to, y: bend)] }
                    if spots[b].node != nil { points.append(CGPoint(x: to, y: rects[e.to].minY)) }
                }
            }
            out.wires.append(.init(points: points, stroke: e.stroke, arrow: e.arrow))
            if let label = e.label, let at = middle(of: points, routes[i].isEmpty) { out.labels.append(name(label, at: at)) }
        }
        out.boxes = zip(flow.nodes, rects).map { .init(rect: $1, text: $0.text, shape: $0.shape) }
        frame(&out, rects)
        if across { turn(&out) }
        out.close()
        return out
    }

    /// 이름표가 놓일 자리: 마지막으로 곧게 내려가는 곳의 가운데.
    private func middle(of points: [CGPoint], _ isBack: Bool) -> CGPoint? {
        guard points.count >= 2 else { return nil }
        let a = isBack ? points[1] : points[points.count - 2], b = isBack ? points[2] : points[points.count - 1]
        return CGPoint(x: (a.x + b.x) / 2, y: (a.y + b.y) / 2 - (isBack ? 0 : em * 0.15))
    }

    private func name(_ text: String, at p: CGPoint) -> ChartPlan.Label {
        let s = labelSize(text), w = across ? s.height : s.width, h = across ? s.width : s.height
        return .init(rect: CGRect(x: p.x - w / 2, y: p.y - h / 2, width: w, height: h), text: text)
    }

    private func labelSize(_ text: String) -> CGSize {
        let s = Setting.size(text, setting.face(setting.small + 0.5), line: (setting.small * 1.4).rounded(), within: em * 8)
        return CGSize(width: s.width + 8, height: s.height)
    }

    /// 층 사이. 이름표가 있으면 그만큼 벌린다.
    private func gap(after l: Int) -> CGFloat {
        let named = zip(flow.edges, routes).filter { $1.count >= 2 && spots[$1[$1.count - 2]].layer == l }.compactMap(\.0.label).map(labelSize)
        let need = named.map { across ? $0.width : $0.height }.max() ?? 0
        return need > 0 ? need + em * 2.1 : em * (flow.groups.isEmpty ? 2.1 : 2.7)
    }

    /// 묶음의 테두리. 남의 상자를 덮게 되면 그리지 않는다.
    private func frame(_ out: inout ChartPlan, _ rects: [CGRect]) {
        for (g, title) in flow.groups.enumerated() {
            let mine = flow.nodes.indices.filter { flow.nodes[$0].group == g }
            guard !mine.isEmpty else { continue }
            let pad = em * 0.8, head = title.isEmpty ? 0 : setting.small * 1.5
            var r = mine.reduce(CGRect.null) { $0.union(rects[$1]) }.insetBy(dx: -pad, dy: -pad)
            if across { r.origin.x -= head; r.size.width += head } else { r.origin.y -= head; r.size.height += head }
            guard !flow.nodes.indices.contains(where: { flow.nodes[$0].group != g && rects[$0].intersects(r) }), !out.frames.contains(where: { $0.intersects(r) }) else { continue }
            out.frames.append(r)
            guard head > 0 else { continue }
            let w = Setting.width(title, setting.label) + 4
            let spot = across ? CGRect(x: r.minX + 5, y: r.minY + 9, width: head, height: w) : CGRect(x: r.minX + 9, y: r.minY + 5, width: w, height: head)
            out.labels.append(.init(rect: spot, text: title, role: .group))
        }
    }

    private func turn(_ out: inout ChartPlan) {
        let flip = { (r: CGRect) in CGRect(x: r.minY, y: r.minX, width: r.height, height: r.width) }
        for i in out.boxes.indices { out.boxes[i].rect = flip(out.boxes[i].rect) }
        for i in out.labels.indices { out.labels[i].rect = flip(out.labels[i].rect) }
        out.frames = out.frames.map(flip)
        for i in out.wires.indices { out.wires[i].points = out.wires[i].points.map { CGPoint(x: $0.y, y: $0.x) } }
    }
}
