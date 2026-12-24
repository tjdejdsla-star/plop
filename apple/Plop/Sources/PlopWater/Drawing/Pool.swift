import CoreGraphics
import Metal

/// 판에 그릴 물. 큰 물방울이 있는 화면과, 답을 기다리는 방울 셋.
protocol Pool: AnyObject {
    /// 다시 그려야 할 때 부른다.
    var onChange: () -> Void { get set }
    /// 더 그려도 달라질 것이 없다.
    var isStill: Bool { get }
    /// 천천히 움직여 자주 그리지 않아도 된다.
    var isBreathing: Bool { get }
    var ripples: Ripples? { get }

    func advance(_ seconds: Double)
    func scene(size: CGSize, scale: Double, isDark: Bool, paper: SIMD3<Float>?) -> WaterScene
    /// 물 뒤에 비치는 것들.
    func glimpses(on device: any MTLDevice) -> [Glimpse]
    /// 판이 보이거나 가려졌다.
    func watched(_ isWatched: Bool)
}
