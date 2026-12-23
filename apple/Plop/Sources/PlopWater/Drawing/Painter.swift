import Metal
import QuartzCore

/// 화면이 바뀌는 박자에 맞춰 물을 그린다. 보이지 않거나 달라질 것이 없으면 완전히 멈춘다.
final class Painter: NSObject, CAMetalDisplayLinkDelegate {
    let layer = CAMetalLayer()
    /// 화면이 앞에 있고 가려지지 않았다.
    var isVisible = false { didSet { if isVisible != oldValue { wake() } } }
    var isDark = false { didSet { if isDark != oldValue { wake() } } }
    var paper: SIMD3<Float>? { didSet { if paper != oldValue { wake() } } }

    private let renderer: WaterRenderer, water: WaterDirector
    private var link: CAMetalDisplayLink?
    private var last: CFTimeInterval?

    init?(_ water: WaterDirector) {
        guard let renderer = WaterRenderer() else { return nil }
        (self.renderer, self.water) = (renderer, water)
        super.init()
        layer.device = renderer.device
        layer.pixelFormat = WaterRenderer.pixel
        layer.colorspace = CGColorSpace(name: CGColorSpace.sRGB)
        layer.isOpaque = false
        layer.framebufferOnly = true
        water.onChange = { [weak self] in self?.wake() }
    }

    func resize(to size: CGSize, scale: CGFloat) {
        guard size.width > 0, size.height > 0 else { return }
        layer.contentsScale = scale
        layer.drawableSize = CGSize(width: (size.width * scale).rounded(), height: (size.height * scale).rounded())
        if link == nil {
            let made = CAMetalDisplayLink(metalLayer: layer)
            made.delegate = self
            made.preferredFrameLatency = 2
            made.add(to: .main, forMode: .common)
            link = made
        }
        wake()
    }

    /// 다시 그리기 시작한다. 그릴 것이 없으면 한 장만 그리고 도로 멈춘다.
    func wake() {
        guard let link else { return }
        if link.isPaused || !isVisible { last = nil }
        link.isPaused = !isVisible
        water.tilt.isOn = isVisible && !water.isStill
    }
    /// 화면에서 치워진다.
    func stop() {
        link?.invalidate()
        link = nil
        water.tilt.isOn = false
    }

    func metalDisplayLink(_ link: CAMetalDisplayLink, needsUpdate update: CAMetalDisplayLink.Update) {
        let now = update.targetPresentationTimestamp, texture = update.drawable.texture
        water.advance(last.map { now - $0 } ?? 1 / 120)
        last = now
        let scale = layer.contentsScale, size = CGSize(width: Double(texture.width) / scale, height: Double(texture.height) / scale)
        let scene = water.scene(size: size, scale: scale, isDark: isDark, paper: paper)
        renderer.draw(scene, waves: water.mind.water.ripples, behind: water.glimpses(on: renderer.device), into: texture) { buffer in
            buffer.present(update.drawable)
        }
        let pace = water.isBreathing ? CAFrameRateRange.calm : .lively
        if link.preferredFrameRateRange != pace { link.preferredFrameRateRange = pace }
        if water.isStill {
            link.isPaused = true
            water.tilt.isOn = false
        }
    }
}

nonisolated extension CAFrameRateRange {
    /// 움직이는 동안의 박자.
    static let lively = CAFrameRateRange(minimum: 80, maximum: 120, preferred: 120)
    /// 숨만 쉬는 동안의 박자. 한 장에 한 픽셀도 가지 않는다.
    static let calm = CAFrameRateRange(minimum: 30, maximum: 60, preferred: 60)
}
