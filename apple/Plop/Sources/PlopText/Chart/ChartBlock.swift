import SwiftUI

/// 상자와 화살표 그림.
struct ChartBlock: View {
    let chart: Chart
    @Environment(\.setting) private var setting
    @Environment(\.room) private var given
    @State private var seen: CGFloat = 0
    @State private var plan = Kept<Key, ChartPlan>()

    private struct Key: Equatable {
        let chart: Chart
        let room: CGFloat
        let setting: Setting
    }

    private var room: CGFloat { given ?? seen }

    var body: some View {
        VStack(alignment: .leading, spacing: 0) {
            if room > 0 { placed(plan(Key(chart: chart, room: room, setting: setting)) { ChartPlan.make(chart, room: room, setting: setting) }) }
        }
        .frame(maxWidth: .infinity, alignment: .leading)
        .onGeometryChange(for: CGFloat.self) { $0.size.width } action: { if given == nil { seen = $0 } }
        .accessibilityElement(children: .ignore)
        .accessibilityLabel("\(Words.chart)\n\(chart.spoken)")
        .accessibilityAddTraits(.isImage)
    }

    @ViewBuilder private func placed(_ plan: ChartPlan) -> some View {
        if plan.size.width <= room {
            ChartDrawing(plan: plan)
        } else if setting.flat {
            let scale = room / plan.size.width
            ChartDrawing(plan: plan).scaleEffect(scale, anchor: .topLeading)
                .frame(width: room, height: plan.size.height * scale, alignment: .topLeading)
        } else {
            ScrollView(.horizontal, showsIndicators: false) { ChartDrawing(plan: plan) }
        }
    }
}

struct ChartDrawing: View {
    let plan: ChartPlan
    @Environment(\.setting) private var setting

    var body: some View {
        ZStack(alignment: .topLeading) {
            Canvas { context, _ in
                for r in plan.frames { context.stroke(Path(roundedRect: r, cornerRadius: 12), with: .color(setting.look.line), lineWidth: 1) }
                for w in plan.wires { draw(w, in: context) }
                for b in plan.boxes { draw(b, in: context) }
                for l in plan.labels where l.role != .group { ground(l, in: context) }
            }
            ForEach(plan.boxes.indices, id: \.self) { i in
                let box = plan.boxes[i]
                Text(box.text)
                    .font(setting.face(setting.table, .medium).font)
                    .tracking(setting.face(setting.table).tracking)
                    .foregroundStyle(box.shape == .circle ? setting.look.paper : setting.look.ink)
                    .line(setting.tableLine, setting.face(setting.table))
                    .multilineTextAlignment(.center)
                    .frame(width: box.rect.width - 4, height: box.rect.height)
                    .offset(x: box.rect.minX + 2, y: box.rect.minY)
            }
            ForEach(plan.labels.indices, id: \.self) { i in label(plan.labels[i]) }
        }
        .frame(width: plan.size.width, height: plan.size.height, alignment: .topLeading)
    }

    private func label(_ l: ChartPlan.Label) -> some View {
        let size = l.role == .wire || l.role == .note || l.role == .part ? setting.small + 0.5 : setting.small
        return Text(l.text)
            .font(setting.face(size, l.role == .part || l.role == .group ? .medium : .regular).font)
            .tracking(setting.face(size).tracking)
            .foregroundStyle(l.role == .group ? setting.look.faint : setting.look.soft)
            .line((size * 1.42).rounded(), setting.face(size))
            .multilineTextAlignment(.center)
            .frame(width: l.rect.width, height: l.rect.height)
            .offset(x: l.rect.minX, y: l.rect.minY)
    }

    private func ground(_ l: ChartPlan.Label, in context: GraphicsContext) {
        switch l.role {
        case .note: context.fill(Path(roundedRect: l.rect, cornerRadius: 8), with: .color(setting.look.fill))
        case .part: context.fill(Path(roundedRect: l.rect, cornerRadius: l.rect.height / 2), with: .color(setting.look.fill))
        default: context.fill(Path(l.rect), with: .color(setting.look.paper))
        }
    }

    private func draw(_ b: ChartPlan.Box, in context: GraphicsContext) {
        let look = setting.look
        switch b.shape {
        case .box: context.fill(Path(roundedRect: b.rect, cornerRadius: 9), with: .color(look.fill))
        case .store:
            context.fill(Path(roundedRect: b.rect, cornerRadius: 9), with: .color(look.fill))
            context.stroke(Path(roundedRect: b.rect.insetBy(dx: 0.5, dy: 0.5), cornerRadius: 9), with: .color(look.faint), lineWidth: 1)
        case .round: context.fill(Path(roundedRect: b.rect, cornerRadius: b.rect.height / 2), with: .color(look.fill))
        case .circle: context.fill(Path(roundedRect: b.rect, cornerRadius: b.rect.height / 2), with: .color(look.ink))
        case .diamond:
            let r = b.rect.insetBy(dx: 0.6, dy: 0.6), cut = min(r.height / 2, setting.table * 0.9)
            let path = Path { p in
                p.addLines([CGPoint(x: r.minX, y: r.midY), CGPoint(x: r.minX + cut, y: r.minY), CGPoint(x: r.maxX - cut, y: r.minY), CGPoint(x: r.maxX, y: r.midY), CGPoint(x: r.maxX - cut, y: r.maxY), CGPoint(x: r.minX + cut, y: r.maxY)])
                p.closeSubpath()
            }
            context.fill(path, with: .color(look.paper))
            context.stroke(path, with: .color(look.soft), style: StrokeStyle(lineWidth: 1.2, lineJoin: .round))
        }
    }

    private func draw(_ w: ChartPlan.Wire, in context: GraphicsContext) {
        guard let end = w.points.last, w.points.count >= 2 else { return }
        let from = w.points[w.points.count - 2], look = setting.look
        guard w.stroke != .hidden else {
            context.stroke(Path { $0.addLines(w.points) }, with: .color(look.line), lineWidth: 1)
            return
        }
        let path = Path { p in
            p.move(to: w.points[0])
            for (corner, next) in zip(w.points.dropFirst(), w.points.dropFirst(2)) { p.addArc(tangent1End: corner, tangent2End: next, radius: 7) }
            p.addLine(to: end)
        }
        let style = StrokeStyle(lineWidth: w.stroke == .thick ? 2 : 1.2, lineCap: .round, lineJoin: .round, dash: w.stroke == .dotted ? [3, 4] : [])
        context.stroke(path, with: .color(look.soft), style: style)
        guard w.arrow else { return }
        let angle = atan2(end.y - from.y, end.x - from.x), size: CGFloat = 6.5
        let head = Path { p in
            p.move(to: end)
            for side in [-1.0, 1.0] { p.addLine(to: CGPoint(x: end.x - size * cos(angle + side * 0.5), y: end.y - size * sin(angle + side * 0.5))) }
            p.closeSubpath()
        }
        context.fill(head, with: .color(look.soft))
    }
}
