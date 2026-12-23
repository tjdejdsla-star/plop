import CoreGraphics
import Metal

/// 물방울 한 장을 그린다. 그리는 데 쓰는 것은 처음에 모두 만들어 두고 셋을 돌려 쓴다.
final class WaterRenderer {
    static let pixel = MTLPixelFormat.bgra8Unorm

    let device: any MTLDevice
    private let queue: any MTLCommandQueue, pipeline: any MTLRenderPipelineState, blank: any MTLTexture
    private let pass = MTLRenderPassDescriptor()
    private var slots: [Slot] = [], turn = 0, tiles = WaterTiles()
    private let free = DispatchSemaphore(value: WaterRenderer.depth)
    private static let depth = 3

    init?(library: (any MTLLibrary)? = nil) {
        guard let device = MTLCreateSystemDefaultDevice(), let queue = device.makeCommandQueue(),
              let library = library ?? (try? device.makeDefaultLibrary(bundle: .module)),
              let pipeline = Self.pipeline(device, library), let blank = Self.blank(device) else { return nil }
        (self.device, self.queue, self.pipeline, self.blank) = (device, queue, pipeline, blank)
        for _ in 0..<Self.depth {
            guard let slot = Slot(device) else { return nil }
            slots.append(slot)
        }
        pass.colorAttachments[0].loadAction = .clear
        pass.colorAttachments[0].clearColor = MTLClearColor(red: 0, green: 0, blue: 0, alpha: 0)
        pass.colorAttachments[0].storeAction = .store
    }

    /// target 에 그린다. 앞의 석 장이 아직 끝나지 않았으면 이번 장은 건너뛰고 거짓을 준다.
    @discardableResult
    func draw(_ scene: WaterScene, waves: Ripples? = nil, behind glimpses: [Glimpse] = [], into target: any MTLTexture,
              finish: ((any MTLCommandBuffer) -> Void)? = nil) -> Bool {
        guard free.wait(timeout: .now()) == .success else { return false }
        let slot = slots[turn], size = Point(Double(scene.view.x), Double(scene.view.y))
        guard slot.hold(WaterTiles.room(for: size)), let buffer = queue.makeCommandBuffer() else { free.signal(); return false }
        turn = (turn + 1) % slots.count
        var scene = scene
        let seen = glimpses.prefix(WaterScene.glimpses)
        scene.tip.w = Float(seen.count)
        for (i, glimpse) in seen.enumerated() { slot.frames[i] = glimpse.frame }
        if let waves, scene.paper.w > 0 { slot.pour(waves) }
        let count = tiles.lay(scene, to: slot.tiles)
        slot.scene.pointee = scene

        pass.colorAttachments[0].texture = target
        guard let encoder = buffer.makeRenderCommandEncoder(descriptor: pass) else { free.signal(); return false }
        if count > 0 {
            encoder.setRenderPipelineState(pipeline)
            encoder.setVertexBuffer(slot.memory, offset: 0, index: 0)
            encoder.setVertexBuffer(slot.memory, offset: Slot.tilesAt, index: 1)
            encoder.setFragmentBuffer(slot.memory, offset: 0, index: 0)
            encoder.setFragmentBuffer(slot.memory, offset: Slot.framesAt, index: 1)
            encoder.setFragmentTexture(slot.waves, index: 0)
            for i in 0..<WaterScene.glimpses { encoder.setFragmentTexture(i < seen.count ? seen[i].picture : blank, index: 1 + i) }
            encoder.drawPrimitives(type: .triangleStrip, vertexStart: 0, vertexCount: 4, instanceCount: count)
        }
        encoder.endEncoding()
        let free = free
        buffer.addCompletedHandler { @Sendable _ in free.signal() }
        finish?(buffer)
        buffer.commit()
        return true
    }

    /// 화면에 올리지 않고 그림 한 장으로 뜬다. 다 그려질 때까지 기다린다.
    func picture(of scene: WaterScene, waves: Ripples? = nil, behind glimpses: [Glimpse] = []) -> CGImage? {
        let scale = Double(scene.view.z), wide = Int((Double(scene.view.x) * scale).rounded()), tall = Int((Double(scene.view.y) * scale).rounded())
        let form = MTLTextureDescriptor.texture2DDescriptor(pixelFormat: Self.pixel, width: wide, height: tall, mipmapped: false)
        form.usage = .renderTarget
        form.storageMode = .shared
        guard let target = device.makeTexture(descriptor: form), let space = CGColorSpace(name: CGColorSpace.sRGB) else { return nil }
        var drawing: (any MTLCommandBuffer)?
        guard draw(scene, waves: waves, behind: glimpses, into: target, finish: { drawing = $0 }) else { return nil }
        drawing?.waitUntilCompleted()
        let order = CGImageAlphaInfo.premultipliedFirst.rawValue | CGBitmapInfo.byteOrder32Little.rawValue
        guard let page = CGContext(data: nil, width: wide, height: tall, bitsPerComponent: 8, bytesPerRow: wide * 4, space: space, bitmapInfo: order),
              let bytes = page.data else { return nil }
        target.getBytes(bytes, bytesPerRow: wide * 4, from: MTLRegionMake2D(0, 0, wide, tall), mipmapLevel: 0)
        return page.makeImage()
    }

    private static func pipeline(_ device: any MTLDevice, _ library: any MTLLibrary) -> (any MTLRenderPipelineState)? {
        let made = MTLRenderPipelineDescriptor()
        made.vertexFunction = library.makeFunction(name: "waterTile")
        made.fragmentFunction = library.makeFunction(name: "waterFill")
        made.colorAttachments[0].pixelFormat = pixel
        return try? device.makeRenderPipelineState(descriptor: made)
    }
    private static func blank(_ device: any MTLDevice) -> (any MTLTexture)? {
        device.makeTexture(descriptor: .texture2DDescriptor(pixelFormat: pixel, width: 1, height: 1, mipmapped: false))
    }
}

/// 뒤에 비치는 것 하나: 화면에 놓인 자리(왼쪽 위와 크기, 엔진 단위)와 그 그림.
struct Glimpse { var frame: SIMD4<Float>, picture: any MTLTexture }

/// 한 장이 쓰는 자리. 화면이 커지지 않는 한 다시 잡지 않는다.
private final class Slot {
    static let framesAt = 1024, tilesAt = 2048
    private static let grid = 28, row = 256

    private(set) var memory: any MTLBuffer
    private(set) var waves: any MTLTexture
    private let device: any MTLDevice, waveMemory: any MTLBuffer
    private var room = 1200

    init?(_ device: any MTLDevice) {
        let form = MTLTextureDescriptor.texture2DDescriptor(pixelFormat: .rg16Snorm, width: Self.grid, height: Self.grid, mipmapped: false)
        form.storageMode = .shared
        guard let memory = device.makeBuffer(length: Self.tilesAt + room * MemoryLayout<WaterTile>.stride, options: .storageModeShared),
              let waveMemory = device.makeBuffer(length: Self.row * Self.grid, options: .storageModeShared),
              let waves = waveMemory.makeTexture(descriptor: form, offset: 0, bytesPerRow: Self.row) else { return nil }
        (self.device, self.memory, self.waveMemory, self.waves) = (device, memory, waveMemory, waves)
    }

    var scene: UnsafeMutablePointer<WaterScene> { memory.contents().assumingMemoryBound(to: WaterScene.self) }
    var frames: UnsafeMutablePointer<SIMD4<Float>> { (memory.contents() + Self.framesAt).assumingMemoryBound(to: SIMD4<Float>.self) }
    var tiles: UnsafeMutablePointer<WaterTile> { (memory.contents() + Self.tilesAt).assumingMemoryBound(to: WaterTile.self) }

    /// 칸이 count 개 들어갈 자리를 마련한다.
    func hold(_ count: Int) -> Bool {
        guard count > room else { return true }
        guard let larger = device.makeBuffer(length: Self.tilesAt + count * MemoryLayout<WaterTile>.stride, options: .storageModeShared) else { return false }
        (memory, room) = (larger, count)
        return true
    }

    /// 물결의 기울기를 성긴 칸에 옮겨 적는다. 화면에서는 부드럽게 이어 읽는다.
    func pour(_ ripples: Ripples) {
        let n = Self.grid, step = 2.1 / Double(n)
        for y in 0..<n {
            let line = (waveMemory.contents() + y * Self.row).assumingMemoryBound(to: SIMD2<Int16>.self)
            for x in 0..<n {
                let at = Point(Double(x) + 0.5, Double(y) + 0.5) * step - 1.05
                let slope = Point(ripples.height(at + Point(step, 0)) - ripples.height(at - Point(step, 0)),
                                  ripples.height(at + Point(0, step)) - ripples.height(at - Point(0, step))) / (2 * step)
                let packed = (slope / 4).clamped(lowerBound: Point(-1, -1), upperBound: Point(1, 1)) * 32767
                line[x] = SIMD2(Int16(packed.x), Int16(packed.y))
            }
        }
    }
}
