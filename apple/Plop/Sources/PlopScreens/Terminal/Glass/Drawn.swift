import CoreGraphics

nonisolated extension Term {
    /// 표의 선과 막대는 글꼴로 그리면 줄 사이가 벌어진다. 칸에 꼭 맞게 직접 긋는다.
    enum Drawn {
        /// U+2500 부터. 왼쪽, 오른쪽, 위, 아래로 뻗는 선: 0 없음, 1 가는 선, 2 굵은 선, 3 두 줄. a 는 둥근 모서리.
        private static let arms: [String] = """
            1100 2200 0011 0022 - - - - - - - - 0101 0201 0102 0202 1001 2001 1002 2002 0110 0210 0120 0220 1010 2010 1020 2020 0111 0211 0121 0112 \
            0122 0221 0212 0222 1011 2011 1021 1012 1022 2021 2012 2022 1101 2101 1201 2201 1102 2102 1202 2202 1110 2110 1210 2210 1120 2120 1220 2220 1111 2111 1211 2211 \
            1121 1112 1122 2121 1221 2112 1212 2221 2212 2122 1222 2222 - - - - 3300 0033 0301 0103 0303 3001 1003 3003 0310 0130 0330 3010 1030 3030 0311 0133 \
            0333 3011 1033 3033 3301 1103 3303 3310 1130 3330 3311 1133 3333 a0101 a1001 a1010 a0110 - - - 1000 0010 0100 0001 2000 0020 0200 0002 1200 0012 2100 0021
            """.split(separator: " ").map(String.init)

        /// 그렸으면 참. 모르는 글자는 글꼴에 맡긴다.
        static func draw(_ code: UInt32, _ pen: CGContext, _ box: CGRect, _ scale: CGFloat) -> Bool {
            if code >= 0x2580 { return block(Int(code) - 0x2580, pen, box, scale) }
            let arms = arms[Int(code) - 0x2500]
            guard arms != "-" else { return false }
            let pixel = 1 / scale
            let thin = max(pixel, (box.width / 8 * scale).rounded() / scale)
            if arms.hasPrefix("a") { corner(arms.dropFirst().map { $0 == "1" }, pen, box, thin) } else { cross(arms.compactMap(\.wholeNumberValue), pen, box, thin, scale) }
            return true
        }

        private static func cross(_ arms: [Int], _ pen: CGContext, _ box: CGRect, _ thin: CGFloat, _ scale: CGFloat) {
            let snap = { (value: CGFloat) in (value * scale).rounded() / scale }
            let (x, y) = (snap(box.midX - thin / 2), snap(box.midY - thin / 2))
            let gap = thin * 2
            /// 그 굵기의 선이 가운데에서 차지하는 자리들.
            func rails(_ weight: Int) -> [(from: CGFloat, width: CGFloat)] {
                switch weight {
                case 0: []
                case 1: [(0, thin)]
                case 2: [(-thin / 2, thin * 2)]
                default: [(-gap / 2, thin), (gap / 2, thin)]
                }
            }
            let across = max(arms[0], arms[1]), along = max(arms[2], arms[3])
            // 만나는 자리가 비지 않게 가로는 세로 선의 너비만큼, 세로는 가로 선의 너비만큼 더 뻗는다
            let sideways = rails(along).map { ($0.from, $0.from + $0.width) }
            let upright = rails(across).map { ($0.from, $0.from + $0.width) }
            let (w0, w1) = (sideways.map(\.0).min() ?? 0, sideways.map(\.1).max() ?? thin)
            let (h0, h1) = (upright.map(\.0).min() ?? 0, upright.map(\.1).max() ?? thin)
            for rail in rails(arms[0]) { pen.fill(CGRect(x: box.minX, y: y + rail.from, width: x + w1 - box.minX, height: rail.width)) }
            for rail in rails(arms[1]) { pen.fill(CGRect(x: x + w0, y: y + rail.from, width: box.maxX - x - w0, height: rail.width)) }
            for rail in rails(arms[2]) { pen.fill(CGRect(x: x + rail.from, y: y + h0, width: rail.width, height: box.maxY - y - h0)) }
            for rail in rails(arms[3]) { pen.fill(CGRect(x: x + rail.from, y: box.minY, width: rail.width, height: y + h1 - box.minY)) }
        }

        private static func corner(_ arms: [Bool], _ pen: CGContext, _ box: CGRect, _ thin: CGFloat) {
            let (x, y, radius) = (box.midX, box.midY, min(box.width, box.height) / 2)
            let side = arms[1] ? box.maxX : box.minX
            let end = arms[2] ? box.maxY : box.minY
            pen.saveGState()
            pen.setLineWidth(thin)
            pen.beginPath()
            pen.move(to: CGPoint(x: x, y: end))
            pen.addArc(tangent1End: CGPoint(x: x, y: y), tangent2End: CGPoint(x: side, y: y), radius: radius)
            pen.addLine(to: CGPoint(x: side, y: y))
            pen.replacePathWithStrokedPath()
            pen.fillPath()
            pen.restoreGState()
        }

        /// U+2580 부터의 막대와 무늬.
        private static func block(_ n: Int, _ pen: CGContext, _ box: CGRect, _ scale: CGFloat) -> Bool {
            let snap = { (value: CGFloat) in (value * scale).rounded() / scale }
            let (w, h) = (box.width, box.height)
            func part(_ x: CGFloat, _ y: CGFloat, _ width: CGFloat, _ height: CGFloat) {
                let (left, low) = (snap(box.minX + w * x), snap(h * y))
                pen.fill(CGRect(x: left, y: low, width: snap(box.minX + w * (x + width)) - left, height: snap(h * (y + height)) - low))
            }
            switch n {
            case 0: part(0, 0.5, 1, 0.5)
            case 1...8: part(0, 0, 1, CGFloat(n) / 8)
            case 9...15: part(0, 0, CGFloat(16 - n) / 8, 1)
            case 16: part(0.5, 0, 0.5, 1)
            case 17...19:
                pen.saveGState()
                pen.setAlpha(CGFloat(n - 16) * 0.25)
                part(0, 0, 1, 1)
                pen.restoreGState()
            case 20: part(0, 0.875, 1, 0.125)
            case 21: part(0.875, 0, 0.125, 1)
            default:
                // 네 귀퉁이의 짝: 왼아래 1, 오른아래 2, 왼위 4, 오른위 8
                let corners = [1, 2, 4, 1 | 2 | 4, 4 | 2, 4 | 8 | 1, 4 | 8 | 2, 8, 8 | 1, 8 | 1 | 2]
                guard n - 22 < corners.count else { return false }
                for (i, spot) in [(0.0, 0.0), (0.5, 0.0), (0.0, 0.5), (0.5, 0.5)].enumerated() where corners[n - 22] & (1 << i) != 0 { part(spot.0, spot.1, 0.5, 0.5) }
            }
            return true
        }
    }
}
