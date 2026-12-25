// plop 화면 찍기 도우미(capture-1210). tools/appshot.mjs 가 부른다(처음 한 번 swiftc 로 묶어 둠).
//   clip video  <영상> <나갈.mp4> [--edge 1280] [--max 20] [--from 0] [--unit auto|1] [--mask x,y,w,h]… [--tap 초,x,y]… [--cap 초,초,글]…
//   clip frames <목록.txt> <나갈.mp4> [--end 초]     목록 한 줄 = "<초> <그림 경로>" (웹 화면 녹화 장면들)
//   clip image  <그림> <나갈.png> [--unit …] [--mask …]…
//   clip sheet  <영상> <나갈.jpg> [--n 4]            AI 가 Read 로 볼 장면 띠(가로로 몇 장)
//   clip light  <영상> <나갈.mp4> [--goal 25000000]   소리·길이·장면 수는 그대로 두고 크기만 줄인 판(mediaout.py)
// 좌표: 0~1 이면 화면 비율(왼쪽 위 기준). 1 보다 크면 점 단위 — --unit auto 는 아이폰 가상 기기(가로 1000px 넘으면 3배, 아니면 2배),
//       --unit 1 은 픽셀 그대로. 표준 출력에 JSON 한 줄({"seconds","width","height","bytes"} 또는 {"error"}).
import Foundation
import AVFoundation
import CoreImage
import AppKit

func emit(_ d: [String: Any], _ code: Int32 = 0) -> Never {
    let j = (try? JSONSerialization.data(withJSONObject: d)) ?? Data("{}".utf8)
    FileHandle.standardOutput.write(j + Data("\n".utf8))
    exit(code)
}
func fail(_ m: String) -> Never { emit(["error": m], 1) }

let argv = Array(CommandLine.arguments.dropFirst())
guard argv.count >= 3 else { fail("쓰는 법: clip video|frames|image|sheet|light <들어올 것> <나갈 것> [옵션]") }
let mode = argv[0], src = argv[1], dst = argv[2]
var opt: [String: [String]] = [:]
do {
    var i = 3
    while i < argv.count {
        if argv[i].hasPrefix("--"), i + 1 < argv.count { opt[String(argv[i].dropFirst(2)), default: []].append(argv[i + 1]); i += 2 } else { i += 1 }
    }
}
func num(_ k: String, _ d: Double) -> Double { Double(opt[k]?.last ?? "") ?? d }
func nums(_ s: String) -> [Double] { s.split(separator: ",").compactMap { Double($0.trimmingCharacters(in: .whitespaces)) } }

struct Tap { let t: Double; let x: Double; let y: Double }
struct Cap { let t0: Double; let t1: Double; let text: String }
let rawMasks: [[Double]] = (opt["mask"] ?? []).flatMap { $0.split(separator: ";").map { nums(String($0)) } }.filter { $0.count == 4 }
let taps: [Tap] = (opt["tap"] ?? []).flatMap { $0.split(separator: ";").map { nums(String($0)) } }.filter { $0.count == 3 }.map { Tap(t: $0[0], x: $0[1], y: $0[2]) }
let caps: [Cap] = (opt["cap"] ?? []).flatMap { $0.split(separator: ";").map(String.init) }.compactMap { s in
    let p = s.split(separator: ",", maxSplits: 2).map { $0.trimmingCharacters(in: .whitespaces) }
    guard p.count == 3, let a = Double(p[0]), let b = Double(p[1]), !p[2].isEmpty else { return nil }
    return Cap(t0: a, t1: b, text: String(p[2].prefix(40)))
}

/// 점 단위 → 비율로 바꿀 배수. W 는 픽셀 가로.
func unitScale(_ W: CGFloat) -> CGFloat {
    let u = opt["unit"]?.last ?? "auto"
    if let v = Double(u), v > 0 { return CGFloat(v) }
    return W >= 1000 ? 3 : 2
}
/// 비율·점 → CoreImage 좌표(왼쪽 아래 기준) 사각형.
func rectIn(_ e: CGRect, _ v: [Double]) -> CGRect {
    let s = unitScale(e.width)
    let frac = v.allSatisfy { $0 <= 1.0 }
    let fx = frac ? v[0] : v[0] * Double(s) / Double(e.width), fy = frac ? v[1] : v[1] * Double(s) / Double(e.height)
    let fw = frac ? v[2] : v[2] * Double(s) / Double(e.width), fh = frac ? v[3] : v[3] * Double(s) / Double(e.height)
    return CGRect(x: e.minX + CGFloat(fx) * e.width, y: e.minY + CGFloat(1 - fy - fh) * e.height,
                  width: CGFloat(fw) * e.width, height: CGFloat(fh) * e.height).intersection(e)
}
func pointIn(_ e: CGRect, _ x: Double, _ y: Double) -> CGPoint {
    let s = unitScale(e.width)
    let fx = x <= 1 && y <= 1 ? x : x * Double(s) / Double(e.width)
    let fy = x <= 1 && y <= 1 ? y : y * Double(s) / Double(e.height)
    return CGPoint(x: e.minX + CGFloat(fx) * e.width, y: e.minY + CGFloat(1 - fy) * e.height)
}

// ---- 가리기: 흐리게 한 뒤 굵은 모자이크(글자가 비쳐 보이지 않게)
func masked(_ img: CIImage) -> CIImage {
    var out = img
    let e = img.extent
    for v in rawMasks {
        let r = rectIn(e, v)
        guard r.width > 1, r.height > 1 else { continue }
        let blur = img.clampedToExtent().applyingGaussianBlur(sigma: Double(max(6, min(r.width, r.height) * 0.3)))
        let cell = max(10, min(r.width, r.height) / 4)
        let px = blur.applyingFilter("CIPixellate", parameters: [kCIInputCenterKey: CIVector(cgPoint: r.origin), kCIInputScaleKey: cell])
        out = px.cropped(to: r).composited(over: out)
    }
    return out
}

// ---- 누른 자리: 흰 고리 + 옅은 그림자 고리 + 가운데 옅은 점, 0.7초 동안 퍼지며 사라짐(무채색)
func grad(_ c: CGPoint, _ r0: CGFloat, _ r1: CGFloat, _ c0: CIColor, _ c1: CIColor) -> CIImage {
    CIFilter(name: "CIRadialGradient", parameters: ["inputCenter": CIVector(cgPoint: c), "inputRadius0": max(0, r0), "inputRadius1": max(0.5, r1),
                                                    "inputColor0": c0, "inputColor1": c1])!.outputImage!
}
func ring(_ c: CGPoint, _ r: CGFloat, _ w: CGFloat, _ col: CIColor) -> CIImage {
    let outer = grad(c, r, r + 1.5, col, .clear)
    let inner = grad(c, r - w, r - w + 1.5, .clear, col)
    return inner.applyingFilter("CISourceInCompositing", parameters: [kCIInputBackgroundImageKey: outer])
        .cropped(to: CGRect(x: c.x - r - 4, y: c.y - r - 4, width: 2 * r + 8, height: 2 * r + 8))
}
func tapped(_ img: CIImage, _ t: Double) -> CIImage {
    var out = img
    let e = img.extent, base = min(e.width, e.height) * 0.055
    for tp in taps {
        let d = t - tp.t
        guard d >= 0, d < 0.7 else { continue }
        let p = CGFloat(d / 0.7), a = CGFloat(pow(Double(1 - p), 1.4))
        let c = pointIn(e, tp.x, tp.y), r = base * (0.75 + 0.6 * p), w = max(2.5, base * 0.2)
        out = ring(c, r + w * 0.6, w * 2.6, CIColor(red: 0, green: 0, blue: 0, alpha: 0.5 * a)).composited(over: out)   // 흰 화면에서도 보이게 짙은 테두리
        out = ring(c, r, w, CIColor(red: 1, green: 1, blue: 1, alpha: 0.95 * a)).composited(over: out)
        out = grad(c, 0, r * 0.7, CIColor(red: 0, green: 0, blue: 0, alpha: 0.16 * a), .clear)
            .cropped(to: CGRect(x: c.x - r, y: c.y - r, width: 2 * r, height: 2 * r)).composited(over: out)
    }
    return out
}

// ---- 자막: 아래 가운데, 검은 반투명 둥근 띠에 흰 글씨
var capCache: [String: CIImage] = [:]
func captionImage(_ text: String, _ e: CGRect) -> CIImage? {
    let key = "\(text)|\(Int(e.width))x\(Int(e.height))"
    if let c = capCache[key] { return c }
    let fs = max(14, min(e.width, e.height) * 0.042)
    guard let g = CIFilter(name: "CITextImageGenerator", parameters: ["inputText": text, "inputFontName": "AppleSDGothicNeo-SemiBold",
                                                                      "inputFontSize": fs, "inputScaleFactor": 1.0])?.outputImage else { return nil }
    let white = g.applyingFilter("CIColorMatrix", parameters: ["inputRVector": CIVector(x: 0, y: 0, z: 0, w: 0), "inputGVector": CIVector(x: 0, y: 0, z: 0, w: 0),
                                                               "inputBVector": CIVector(x: 0, y: 0, z: 0, w: 0), "inputAVector": CIVector(x: 0, y: 0, z: 0, w: 1),
                                                               "inputBiasVector": CIVector(x: 1, y: 1, z: 1, w: 0)])
    let padX = fs * 0.8, padY = fs * 0.45, tw = g.extent.width, th = g.extent.height
    let box = CGRect(x: e.midX - tw / 2 - padX, y: e.minY + e.height * 0.06, width: tw + padX * 2, height: th + padY * 2)
    let bgCol = CIColor(red: 0, green: 0, blue: 0, alpha: 0.62)
    let bg = CIFilter(name: "CIRoundedRectangleGenerator", parameters: ["inputExtent": CIVector(cgRect: box), "inputRadius": box.height / 2, "inputColor": bgCol])?.outputImage
        ?? CIImage(color: bgCol).cropped(to: box)
    let txt = white.transformed(by: CGAffineTransform(translationX: box.minX + padX - g.extent.minX, y: box.minY + padY - g.extent.minY))
    let img = txt.composited(over: bg)
    capCache[key] = img
    return img
}
func captioned(_ img: CIImage, _ t: Double) -> CIImage {
    guard let c = caps.first(where: { t >= $0.t0 && t < $0.t1 }), let ci = captionImage(c.text, img.extent) else { return img }
    return ci.composited(over: img)
}

func even(_ v: CGFloat) -> CGFloat { max(2, (v / 2).rounded() * 2) }
func bytes(_ p: String) -> Int { ((try? FileManager.default.attributesOfItem(atPath: p))?[.size] as? Int) ?? 0 }

// ---- 영상 다듬기
// 초당 30장으로 고르게 다시 쓴다. 가상 아이폰 녹화는 화면이 멈춰 있으면 장면이 몇 초씩 비는데,
// 그대로 두면 자막·누른 자리가 다음 장면이 올 때까지 남는다. 빈 사이는 앞 장면을 붙들어 채운다.
func videoMode() -> Never {
    let asset = AVURLAsset(url: URL(fileURLWithPath: src))
    let dur = CMTimeGetSeconds(asset.duration)
    guard dur.isFinite, dur > 0, let track = asset.tracks(withMediaType: .video).first else { fail("영상이 아니거나 비어 있어요") }
    let nat = track.naturalSize.applying(track.preferredTransform)
    let W = abs(nat.width), H = abs(nat.height)
    let from = max(0, min(num("from", 0), dur - 0.1)), len = min(dur - from, max(1, min(num("max", 20), 60)))
    let s = min(1, CGFloat(num("edge", 1280)) / max(W, H))
    let rw = even(W * s), rh = even(H * s)
    guard let reader = try? AVAssetReader(asset: asset) else { fail("영상을 못 읽었어요") }
    let out = AVAssetReaderTrackOutput(track: track, outputSettings: [kCVPixelBufferPixelFormatTypeKey as String: kCVPixelFormatType_32BGRA])
    reader.add(out)
    guard reader.startReading() else { fail("영상을 못 읽었어요: \(reader.error?.localizedDescription ?? "?")") }
    let xf = track.preferredTransform
    func pull() -> (Double, CIImage)? {
        while let sb = out.copyNextSampleBuffer() {
            guard let pb = CMSampleBufferGetImageBuffer(sb) else { continue }
            var img = CIImage(cvPixelBuffer: pb)
            if xf != .identity { img = img.transformed(by: xf) }
            return (CMTimeGetSeconds(CMSampleBufferGetPresentationTimeStamp(sb)), img)
        }
        return nil
    }
    try? FileManager.default.removeItem(atPath: dst)
    guard let wr = try? AVAssetWriter(outputURL: URL(fileURLWithPath: dst), fileType: .mp4) else { fail("영상 파일을 못 만들었어요") }
    let w = Int(rw), h = Int(rh)
    let input = AVAssetWriterInput(mediaType: .video, outputSettings: [AVVideoCodecKey: AVVideoCodecType.h264, AVVideoWidthKey: w, AVVideoHeightKey: h,
                                                                        AVVideoCompressionPropertiesKey: [AVVideoAverageBitRateKey: 5_000_000]])
    input.expectsMediaDataInRealTime = false
    let ad = AVAssetWriterInputPixelBufferAdaptor(assetWriterInput: input, sourcePixelBufferAttributes: [kCVPixelBufferPixelFormatTypeKey as String: kCVPixelFormatType_32BGRA,
                                                                                                         kCVPixelBufferWidthKey as String: w, kCVPixelBufferHeightKey as String: h])
    wr.add(input)
    wr.shouldOptimizeForNetworkUse = true
    wr.startWriting()
    wr.startSession(atSourceTime: .zero)
    let ctx = CIContext(options: [.cacheIntermediates: false])
    let fps = 30
    let n = max(1, Int((len * Double(fps)).rounded()))
    var cur: CIImage? = nil
    var next = pull()
    var made = 0
    for i in 0..<n {
        let t = Double(i) / Double(fps)
        while let nx = next, nx.0 <= from + t + 0.0005 { cur = nx.1; next = pull() }
        if cur == nil, let nx = next { cur = nx.1 }
        guard var img = cur else { break }
        img = masked(img)
        img = tapped(img, t)
        img = captioned(img, t)
        let e = img.extent
        img = img.transformed(by: CGAffineTransform(translationX: -e.minX, y: -e.minY)).transformed(by: CGAffineTransform(scaleX: rw / e.width, y: rh / e.height))
        guard let pool = ad.pixelBufferPool else { break }
        var pb: CVPixelBuffer?
        CVPixelBufferPoolCreatePixelBuffer(nil, pool, &pb)
        guard let b = pb else { break }
        ctx.render(img.cropped(to: CGRect(x: 0, y: 0, width: rw, height: rh)), to: b)
        while !input.isReadyForMoreMediaData { usleep(2000) }
        if ad.append(b, withPresentationTime: CMTime(value: CMTimeValue(i), timescale: CMTimeScale(fps))) { made += 1 }
    }
    reader.cancelReading()
    input.markAsFinished()
    wr.endSession(atSourceTime: CMTime(value: CMTimeValue(n), timescale: CMTimeScale(fps)))
    let sem = DispatchSemaphore(value: 0)
    wr.finishWriting { sem.signal() }
    sem.wait()
    guard wr.status == .completed, made > 0 else { fail("영상 내보내기 실패: \(wr.error?.localizedDescription ?? "?")") }
    emit(["seconds": (len * 10).rounded() / 10, "width": w, "height": h, "bytes": bytes(dst)])
}

// ---- 장면들 → 영상 (웹 화면 녹화)
func cgImage(_ p: String) -> CGImage? {
    guard let s = CGImageSourceCreateWithURL(URL(fileURLWithPath: p) as CFURL, nil) else { return nil }
    return CGImageSourceCreateImageAtIndex(s, 0, nil)
}
func framesMode() -> Never {
    guard let text = try? String(contentsOfFile: src, encoding: .utf8) else { fail("장면 목록을 못 읽었어요") }
    let rows: [(Double, String)] = text.split(separator: "\n").compactMap { l in
        let p = l.split(separator: " ", maxSplits: 1).map(String.init)
        guard p.count == 2, let t = Double(p[0]) else { return nil }
        return (t, p[1])
    }.sorted { $0.0 < $1.0 }
    guard let first = rows.first, let img0 = cgImage(first.1) else { fail("장면이 없어요") }
    let w = Int(even(CGFloat(img0.width))), h = Int(even(CGFloat(img0.height)))
    try? FileManager.default.removeItem(atPath: dst)
    guard let wr = try? AVAssetWriter(outputURL: URL(fileURLWithPath: dst), fileType: .mp4) else { fail("영상 파일을 못 만들었어요") }
    let input = AVAssetWriterInput(mediaType: .video, outputSettings: [AVVideoCodecKey: AVVideoCodecType.h264, AVVideoWidthKey: w, AVVideoHeightKey: h,
                                                                        AVVideoCompressionPropertiesKey: [AVVideoAverageBitRateKey: 8_000_000]])
    input.expectsMediaDataInRealTime = false
    let ad = AVAssetWriterInputPixelBufferAdaptor(assetWriterInput: input, sourcePixelBufferAttributes: [kCVPixelBufferPixelFormatTypeKey as String: kCVPixelFormatType_32BGRA,
                                                                                                         kCVPixelBufferWidthKey as String: w, kCVPixelBufferHeightKey as String: h])
    wr.add(input)
    wr.startWriting()
    wr.startSession(atSourceTime: .zero)
    let t0 = first.0
    var last = -1.0, lastImg: CGImage = img0
    func put(_ img: CGImage, _ t: Double) {
        guard t > last + 0.001, let pool = ad.pixelBufferPool else { return }
        var pb: CVPixelBuffer?
        CVPixelBufferPoolCreatePixelBuffer(nil, pool, &pb)
        guard let b = pb else { return }
        CVPixelBufferLockBaseAddress(b, [])
        if let ctx = CGContext(data: CVPixelBufferGetBaseAddress(b), width: w, height: h, bitsPerComponent: 8, bytesPerRow: CVPixelBufferGetBytesPerRow(b),
                               space: CGColorSpaceCreateDeviceRGB(), bitmapInfo: CGImageAlphaInfo.premultipliedFirst.rawValue | CGBitmapInfo.byteOrder32Little.rawValue) {
            ctx.setFillColor(CGColor(gray: 1, alpha: 1)); ctx.fill(CGRect(x: 0, y: 0, width: w, height: h))
            ctx.draw(img, in: CGRect(x: 0, y: 0, width: w, height: h))
        }
        CVPixelBufferUnlockBaseAddress(b, [])
        while !input.isReadyForMoreMediaData { usleep(2000) }
        if ad.append(b, withPresentationTime: CMTime(seconds: t, preferredTimescale: 600)) { last = t }
    }
    for (t, p) in rows {
        guard let img = cgImage(p) else { continue }
        put(img, t - t0)
        lastImg = img
    }
    let end = max(last + 0.1, num("end", last + 0.5))
    put(lastImg, end - 0.04)   // 마지막 장면을 끝까지 붙들기
    input.markAsFinished()
    wr.endSession(atSourceTime: CMTime(seconds: end, preferredTimescale: 600))
    let sem = DispatchSemaphore(value: 0)
    wr.finishWriting { sem.signal() }
    sem.wait()
    guard wr.status == .completed else { fail("영상 만들기 실패: \(wr.error?.localizedDescription ?? "?")") }
    emit(["seconds": (end * 10).rounded() / 10, "width": w, "height": h, "bytes": bytes(dst)])
}

// ---- 그림 가리기
func imageMode() -> Never {
    guard let img = CIImage(contentsOf: URL(fileURLWithPath: src)) else { fail("그림을 못 읽었어요") }
    let out = masked(img)
    let ctx = CIContext()
    do { try ctx.writePNGRepresentation(of: out, to: URL(fileURLWithPath: dst), format: .RGBA8, colorSpace: CGColorSpaceCreateDeviceRGB()) }
    catch { fail("그림을 못 썼어요: \(error.localizedDescription)") }
    emit(["width": Int(out.extent.width), "height": Int(out.extent.height), "bytes": bytes(dst)])
}

// ---- 장면 띠(AI 가 Read 로 영상 내용을 확인)
func sheetMode() -> Never {
    let asset = AVURLAsset(url: URL(fileURLWithPath: src))
    let dur = CMTimeGetSeconds(asset.duration)
    guard dur.isFinite, dur > 0 else { fail("영상이 아니에요") }
    let n = max(2, min(6, Int(num("n", 4))))
    let gen = AVAssetImageGenerator(asset: asset)
    gen.appliesPreferredTrackTransform = true
    gen.maximumSize = CGSize(width: 900, height: 900)
    gen.requestedTimeToleranceBefore = CMTime(seconds: 0.1, preferredTimescale: 600)
    gen.requestedTimeToleranceAfter = CMTime(seconds: 0.1, preferredTimescale: 600)
    var shots: [CGImage] = []
    for i in 0..<n {
        let at = CMTime(seconds: dur * (Double(i) + 0.5) / Double(n), preferredTimescale: 600)
        if let cg = try? gen.copyCGImage(at: at, actualTime: nil) { shots.append(cg) }
    }
    guard let f = shots.first else { fail("장면을 못 뽑았어요") }
    let hh = 640.0, gap = 12.0
    let ws = shots.map { Double($0.width) * hh / Double($0.height) }
    let W = Int(ws.reduce(0, +) + gap * Double(shots.count + 1)), H = Int(hh + gap * 2)
    guard let ctx = CGContext(data: nil, width: W, height: H, bitsPerComponent: 8, bytesPerRow: 0, space: CGColorSpaceCreateDeviceRGB(),
                              bitmapInfo: CGImageAlphaInfo.premultipliedLast.rawValue) else { fail("띠를 못 만들었어요") }
    ctx.setFillColor(CGColor(gray: 0.92, alpha: 1)); ctx.fill(CGRect(x: 0, y: 0, width: W, height: H))
    var x = gap
    for (img, w) in zip(shots, ws) { ctx.draw(img, in: CGRect(x: x, y: gap, width: w, height: hh)); x += w + gap }
    _ = f
    guard let out = ctx.makeImage(), let d = CGImageDestinationCreateWithURL(URL(fileURLWithPath: dst) as CFURL, "public.jpeg" as CFString, 1, nil) else { fail("띠를 못 썼어요") }
    CGImageDestinationAddImage(d, out, [kCGImageDestinationLossyCompressionQuality: 0.8] as CFDictionary)
    guard CGImageDestinationFinalize(d) else { fail("띠를 못 썼어요") }
    emit(["width": W, "height": H, "frames": shots.count, "bytes": bytes(dst)])
}

// ---- 가벼운 판: 폰으로 보낼 때 쓴다. 장면은 하나도 버리지 않고 비트레이트와 크기만 낮춘다.
func lightMode() -> Never {
    let asset = AVURLAsset(url: URL(fileURLWithPath: src))
    let dur = CMTimeGetSeconds(asset.duration)
    guard dur.isFinite, dur > 0, let vt = asset.tracks(withMediaType: .video).first else { fail("영상이 아니거나 비어 있어요") }
    if vt.hasMediaCharacteristic(.containsHDRVideo) { fail("HDR 영상은 색이 달라져서 줄이지 않아요") }
    guard let reader = try? AVAssetReader(asset: asset) else { fail("영상을 못 읽었어요") }
    // 초당 3Mbps 까지, 긴 영상은 목표 크기에 맞춰 더 낮춘다. 1080p 로 볼 만하지 않은 비트면 화면도 줄인다.
    let bps = Int(min(3_000_000, max(600_000, num("goal", 25_000_000) * 8 / dur - 128_000)))
    let edge: CGFloat = bps >= 2_000_000 ? 1920 : bps >= 1_000_000 ? 1280 : 960
    let nat = vt.naturalSize, s = min(1, edge / max(nat.width, nat.height))
    let w = Int(even(nat.width * s)), h = Int(even(nat.height * s))
    let vout = AVAssetReaderTrackOutput(track: vt, outputSettings: [kCVPixelBufferPixelFormatTypeKey as String: kCVPixelFormatType_420YpCbCr8BiPlanarVideoRange])
    vout.alwaysCopiesSampleData = false
    reader.add(vout)
    try? FileManager.default.removeItem(atPath: dst)
    guard let wr = try? AVAssetWriter(outputURL: URL(fileURLWithPath: dst), fileType: .mp4) else { fail("영상 파일을 못 만들었어요") }
    let vin = AVAssetWriterInput(mediaType: .video, outputSettings: [AVVideoCodecKey: AVVideoCodecType.h264, AVVideoWidthKey: w, AVVideoHeightKey: h,
        AVVideoCompressionPropertiesKey: [AVVideoAverageBitRateKey: bps, AVVideoProfileLevelKey: AVVideoProfileLevelH264HighAutoLevel,
                                          AVVideoMaxKeyFrameIntervalDurationKey: 2] as [String: Any]])
    vin.expectsMediaDataInRealTime = false
    vin.transform = vt.preferredTransform
    wr.add(vin)
    var pairs: [(AVAssetReaderOutput, AVAssetWriterInput)] = [(vout, vin)]
    if let at = asset.tracks(withMediaType: .audio).first {
        let pcm: [String: Any] = [AVFormatIDKey: kAudioFormatLinearPCM, AVSampleRateKey: 48000, AVNumberOfChannelsKey: 2,
                                  AVLinearPCMBitDepthKey: 16, AVLinearPCMIsFloatKey: false, AVLinearPCMIsBigEndianKey: false, AVLinearPCMIsNonInterleaved: false]
        let aout = AVAssetReaderTrackOutput(track: at, outputSettings: pcm)
        let ain = AVAssetWriterInput(mediaType: .audio, outputSettings: [AVFormatIDKey: kAudioFormatMPEG4AAC, AVSampleRateKey: 48000,
                                                                          AVNumberOfChannelsKey: 2, AVEncoderBitRateKey: 128_000])
        ain.expectsMediaDataInRealTime = false
        guard reader.canAdd(aout), wr.canAdd(ain) else { fail("소리를 옮기지 못해요") }   // 소리를 잃은 판은 만들지 않는다
        reader.add(aout)
        wr.add(ain)
        pairs.append((aout, ain))
    }
    wr.shouldOptimizeForNetworkUse = true
    guard reader.startReading(), wr.startWriting() else { fail("영상을 못 읽었어요") }
    wr.startSession(atSourceTime: .zero)
    let group = DispatchGroup()
    for (i, p) in pairs.enumerated() {
        group.enter()
        var over = false
        p.1.requestMediaDataWhenReady(on: DispatchQueue(label: "light.\(i)")) {
            while !over && p.1.isReadyForMoreMediaData {
                if let sb = p.0.copyNextSampleBuffer(), p.1.append(sb) { continue }
                over = true
                p.1.markAsFinished()
                group.leave()
            }
        }
    }
    group.wait()
    guard reader.status == .completed else { wr.cancelWriting(); fail("영상을 끝까지 못 읽었어요: \(reader.error?.localizedDescription ?? "?")") }
    let sem = DispatchSemaphore(value: 0)
    wr.finishWriting { sem.signal() }
    sem.wait()
    guard wr.status == .completed else { fail("영상 내보내기 실패: \(wr.error?.localizedDescription ?? "?")") }
    let made = CMTimeGetSeconds(AVURLAsset(url: URL(fileURLWithPath: dst)).duration)
    guard abs(made - dur) < max(0.5, dur * 0.02) else { fail("길이가 달라졌어요") }
    emit(["seconds": (made * 10).rounded() / 10, "width": w, "height": h, "bytes": bytes(dst)])
}

switch mode {
case "light": lightMode()
case "video": videoMode()
case "frames": framesMode()
case "image": imageMode()
case "sheet": sheetMode()
default: fail("모르는 방식: \(mode)")
}
