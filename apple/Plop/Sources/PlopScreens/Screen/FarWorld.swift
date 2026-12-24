#if os(iOS)
import QuartzCore
import UIKit

/// Mac 화면의 그림. 조각을 층마다 끼운다.
final class FarWorld {
    let layer = CALayer()
    private var tiles: [Int: CALayer] = [:]

    init() {
        layer.anchorPoint = .zero
        layer.masksToBounds = true
    }

    func use(_ size: CGSize, _ new: [Far.Tile]) {
        tiles.values.forEach { $0.removeFromSuperlayer() }
        tiles = [:]
        Self.still { layer.bounds = CGRect(origin: .zero, size: size) }
        draw(new)
    }

    func draw(_ new: [Far.Tile]) {
        Self.still { for tile in new { (tiles[tile.at] ?? make(tile)).contents = tile.surface } }
    }

    /// 왼쪽 위가 놓일 자리와 크기.
    func place(at origin: CGPoint, _ scale: CGFloat) {
        layer.position = origin
        layer.setAffineTransform(CGAffineTransform(scaleX: scale, y: scale))
    }

    private func make(_ tile: Far.Tile) -> CALayer {
        let part = CALayer()
        part.frame = CGRect(x: tile.box.x, y: tile.box.y, width: tile.box.width, height: tile.box.height)
        part.isOpaque = true
        part.minificationFilter = .trilinear
        layer.addSublayer(part)
        tiles[tile.at] = part
        return part
    }

    /// 저절로 미끄러지지 않고 바로.
    static func still(_ act: () -> Void) {
        CATransaction.begin()
        CATransaction.setDisableActions(true)
        act()
        CATransaction.commit()
    }

    /// Mac 이 모양을 주지 않을 때의 커서.
    static let arrow = UIGraphicsImageRenderer(size: CGSize(width: 18, height: 26)).image { _ in
        let path = UIBezierPath()
        path.move(to: CGPoint(x: 1, y: 1))
        for (x, y) in [(1, 20), (6, 15.5), (9.5, 23.5), (12.5, 22), (9, 14.5), (15.5, 14.5)] as [(CGFloat, CGFloat)] { path.addLine(to: CGPoint(x: x, y: y)) }
        path.close()
        UIColor.black.setFill()
        path.fill()
        UIColor.white.setStroke()
        (path.lineWidth, path.lineJoinStyle) = (1.4, .round)
        path.stroke()
    }
}
#endif
