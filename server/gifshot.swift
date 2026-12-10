// 핀터레스트 움직이는 그림(GIF·움직이는 WebP·APNG)에서 고르게 몇 장을 뽑아 JPEG 로 둔다. pinterest.py 가 부른다.
// 쓰기: swift gifshot.swift <그림> <장면 파일 앞머리> [장수] [긴 변 최대]   → 표준 출력에 JSON 한 줄
import Foundation
import ImageIO
import UniformTypeIdentifiers

let a = CommandLine.arguments
guard a.count >= 3 else { print("{\"error\":\"args\"}"); exit(2) }
let want = a.count > 3 ? max(1, min(8, Int(a[3]) ?? 4)) : 4
let edge = a.count > 4 ? max(200, min(2000, Int(a[4]) ?? 736)) : 736
guard let src = CGImageSourceCreateWithURL(URL(fileURLWithPath: a[1]) as CFURL, nil) else { print("{\"error\":\"open\"}"); exit(1) }
let count = CGImageSourceGetCount(src)
var total = 0.0
for i in 0..<count {
    let p = CGImageSourceCopyPropertiesAtIndex(src, i, nil) as? [CFString: Any] ?? [:]
    let g = (p[kCGImagePropertyGIFDictionary] as? [CFString: Any]) ?? (p[kCGImagePropertyPNGDictionary] as? [CFString: Any]) ?? [:]
    let d = (g[kCGImagePropertyGIFUnclampedDelayTime] as? Double) ?? (g[kCGImagePropertyGIFDelayTime] as? Double) ?? 0.1
    total += d > 0.01 ? d : 0.1
}
let n = min(want, count)
var out: [String] = []
let opts: [CFString: Any] = [kCGImageSourceCreateThumbnailFromImageAlways: true, kCGImageSourceThumbnailMaxPixelSize: edge,
                             kCGImageSourceCreateThumbnailWithTransform: true]
for k in 0..<n {
    let idx = n == 1 ? 0 : Int((Double(k) * Double(count - 1) / Double(n - 1)).rounded())
    guard let img = CGImageSourceCreateThumbnailAtIndex(src, idx, opts as CFDictionary) else { continue }
    let path = "\(a[2])-\(k + 1).jpg"
    guard let dst = CGImageDestinationCreateWithURL(URL(fileURLWithPath: path) as CFURL, UTType.jpeg.identifier as CFString, 1, nil) else { continue }
    CGImageDestinationAddImage(dst, img, [kCGImageDestinationLossyCompressionQuality: 0.82] as CFDictionary)
    if CGImageDestinationFinalize(dst) { out.append(path) }
}
let j: [String: Any] = ["frames": count, "seconds": (total * 10).rounded() / 10, "shots": out]
if let d = try? JSONSerialization.data(withJSONObject: j), let s = String(data: d, encoding: .utf8) { print(s) }
