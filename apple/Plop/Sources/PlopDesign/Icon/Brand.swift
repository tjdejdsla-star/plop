import SwiftUI

/// 앱의 이름. 여섯 방울과 글자가 한 줄로 놓인다. 화면의 맨 위에서만 쓴다.
public struct BrandMark: View {
    private let height: CGFloat

    /// height 는 p 의 꼬리까지 잰 높이.
    public init(height: CGFloat = 24) { self.height = height }

    public var body: some View {
        let part = height / 24
        HStack(alignment: .top, spacing: 0) {
            // 글자의 가운데 띠에 방울들이 걸친다
            VectorMark(vector: .plop, side: 17.7 * part, weight: .regular)
                .offset(x: -1.1 * part, y: -1.3 * part)
                .frame(width: 25.8 * part, alignment: .leading)
            VectorMark(vector: .word, side: height, weight: .regular)
        }
        .frame(height: height, alignment: .top)
        .accessibilityElement()
        .accessibilityLabel("plop")
    }
}

/// "plop" 네 글자가 물이 스미듯 굵어지며 나오고, 도로 가늘어지며 걷힌다. 앱을 켤 때만 쓴다.
public struct BrandWord: View {
    private let height: CGFloat, rise: Double, set: Double

    /// 나오기 시작한 뒤와 걷히기 시작한 뒤로 흐른 초.
    public init(height: CGFloat, rise: Double, set: Double) { (self.height, self.rise, self.set) = (height, rise, set) }

    public var body: some View {
        let scale = height / Vector.word.box.height
        Canvas { page, _ in
            // 번질 때 바깥으로 조금 나온다
            page.translateBy(x: Self.room, y: Self.room)
            page.scaleBy(x: scale, y: scale)
            for (i, letter) in Self.letters.enumerated() {
                let wet = wetness(of: i)
                guard wet.light > 0 else { continue }
                page.drawLayer { page in
                    page.opacity = wet.light
                    for piece in letter { Self.draw(piece, wet.width, on: &page) }
                }
            }
        }
        .frame(width: Vector.word.box.width * scale + Self.room * 2, height: height + Self.room * 2)
        .padding(-Self.room)
        .accessibilityHidden(true)
    }

    private static let room: CGFloat = 4

    /// width 가 0 보다 작으면 획을 그만큼 안으로 깎고, 크면 바깥으로 불린다.
    private static func draw(_ piece: Path, _ width: Double, on page: inout GraphicsContext) {
        let edge = StrokeStyle(lineWidth: abs(width) * 2, lineJoin: .round)
        guard width < 0 else {
            page.fill(piece, with: .foreground)
            if width > 0 { page.stroke(piece, with: .foreground, style: edge) }
            return
        }
        page.drawLayer { page in
            page.fill(piece, with: .foreground)
            page.blendMode = .destinationOut
            page.stroke(piece, with: .color(.black), style: edge)
        }
    }

    private func wetness(of i: Int) -> (width: Double, light: Double) {
        if set > 0 {
            let part = min(1, set / 0.22)
            return (-4.9 * Self.eased(part / 0.9), 1 - Self.eased((part - 0.35) / 0.65))
        }
        let time = rise - 0.05 * Double(i), part = min(1, max(0, time / 0.56))
        // 살짝 도톰해졌다가 제 굵기로 마른다
        let width = part < 0.7 ? -4.9 + 5.45 * (1 - pow(1 - part / 0.7, 2.3)) : 0.55 * (1 - Self.eased((part - 0.7) / 0.3))
        return (width, Self.eased(time / 0.07))
    }
    private static func eased(_ x: Double) -> Double { let u = min(1, max(0, x)); return u * u * (3 - 2 * u) }

    /// 글자마다의 조각. 기둥과 고리는 따로 깎아야 겹친 데가 파이지 않는다.
    private static let letters: [[Path]] = {
        var parts: [Path] = []
        Vector.word.path.forEach { element in
            switch element {
            case .move(let to): parts.append(Path { $0.move(to: to) })
            case .line(let to): parts[parts.count - 1].addLine(to: to)
            case .quadCurve(let to, let control): parts[parts.count - 1].addQuadCurve(to: to, control: control)
            case .curve(let to, let first, let second): parts[parts.count - 1].addCurve(to: to, control1: first, control2: second)
            case .closeSubpath: parts[parts.count - 1].closeSubpath()
            }
        }
        // 적힌 차례: p 의 고리·기둥·구멍, l, o 의 고리·구멍, p 의 고리·기둥·구멍
        func whole(_ i: Int, _ hole: Int) -> Path { var path = parts[i]; path.addPath(parts[hole]); return path }
        return [[whole(0, 2), parts[1]], [parts[3]], [whole(4, 5)], [whole(6, 8), parts[7]]]
    }()
}

private nonisolated extension Vector {
    /// "plop" 네 글자.
    static let word = Vector(CGSize(width: 186.3, height: 92), at: 92, isJoined: true, """
        M25.7 73Q20.2 73 15.9 70.65Q11.6 68.3 9.15 64.2Q6.7 60.1 6.7 54.9L6.7 41.1Q6.7 35.9 9.2 31.8Q11.7 27.7 16 25.35Q20.3 23 25.7 23\
        Q32.2 23 37.45 26.35Q42.7 29.7 45.75 35.35Q48.8 41 48.8 48.1Q48.8 55.1 45.75 60.75Q42.7 66.4 37.45 69.7Q32.2 73 25.7 73ZM0 92L0 24\
        L11 24L11 36.9L9.1 48.6L11 60.2L11 92ZM23.9 62.6Q27.9 62.6 30.95 60.75Q34 58.9 35.75 55.6Q37.5 52.3 37.5 48Q37.5 43.7 35.75 40.4\
        Q34 37.1 30.95 35.25Q27.9 33.4 23.9 33.4Q19.9 33.4 16.8 35.25Q13.7 37.1 12 40.4Q10.3 43.7 10.3 48Q10.3 52.3 12 55.6\
        Q13.7 58.9 16.8 60.75Q19.9 62.6 23.9 62.6ZM58 72L58 0L69 0L69 72ZM103.2 73Q96.2 73 90.5 69.65Q84.8 66.3 81.45 60.6\
        Q78.1 54.9 78.1 47.9Q78.1 40.9 81.45 35.3Q84.8 29.7 90.5 26.35Q96.2 23 103.2 23Q110.3 23 116 26.3Q121.7 29.6 125.05 35.25\
        Q128.4 40.9 128.4 47.9Q128.4 54.9 125.05 60.6Q121.7 66.3 116 69.65Q110.3 73 103.2 73ZM103.2 62.4Q107.3 62.4 110.45 60.55\
        Q113.6 58.7 115.35 55.4Q117.1 52.1 117.1 47.9Q117.1 43.7 115.3 40.5Q113.5 37.3 110.4 35.45Q107.3 33.6 103.2 33.6\
        Q99.2 33.6 96.05 35.45Q92.9 37.3 91.15 40.5Q89.4 43.7 89.4 47.9Q89.4 52.1 91.15 55.4Q92.9 58.7 96.05 60.55Q99.2 62.4 103.2 62.4Z\
        M163.2 73Q157.7 73 153.4 70.65Q149.1 68.3 146.65 64.2Q144.2 60.1 144.2 54.9L144.2 41.1Q144.2 35.9 146.7 31.8\
        Q149.2 27.7 153.5 25.35Q157.8 23 163.2 23Q169.7 23 174.95 26.35Q180.2 29.7 183.25 35.35Q186.3 41 186.3 48.1\
        Q186.3 55.1 183.25 60.75Q180.2 66.4 174.95 69.7Q169.7 73 163.2 73ZM137.5 92L137.5 24L148.5 24L148.5 36.9L146.6 48.6L148.5 60.2\
        L148.5 92ZM161.4 62.6Q165.4 62.6 168.45 60.75Q171.5 58.9 173.25 55.6Q175 52.3 175 48Q175 43.7 173.25 40.4Q171.5 37.1 168.45 35.25\
        Q165.4 33.4 161.4 33.4Q157.4 33.4 154.3 35.25Q151.2 37.1 149.5 40.4Q147.8 43.7 147.8 48Q147.8 52.3 149.5 55.6\
        Q151.2 58.9 154.3 60.75Q157.4 62.6 161.4 62.6Z
        """)
}
