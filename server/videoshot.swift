// 플롭-238: 받은 영상에서 길이·크기·찍은 때를 읽고 장면 몇 장을 JPEG 로 뽑는다. server.save_files 가 부른다.
// 쓰기: swift videoshot.swift <영상> <장면 파일 앞머리> [장수]   → 표준 출력에 JSON 한 줄
import AVFoundation
import AppKit

let a = CommandLine.arguments
guard a.count >= 3 else { print("{\"error\":\"args\"}"); exit(2) }
let asset = AVURLAsset(url: URL(fileURLWithPath: a[1]))
let n = a.count > 3 ? max(1, min(8, Int(a[3]) ?? 4)) : 4
let dur = CMTimeGetSeconds(asset.duration)
var w = 0.0, h = 0.0
if let t = asset.tracks(withMediaType: .video).first {
    let s = t.naturalSize.applying(t.preferredTransform)
    w = abs(s.width); h = abs(s.height)
}
guard dur.isFinite, dur > 0, w > 0 else { print("{\"error\":\"not a video\"}"); exit(1) }
let made = asset.creationDate?.dateValue.map { ISO8601DateFormatter().string(from: $0) } ?? ""
let hasSound = !asset.tracks(withMediaType: .audio).isEmpty
let gen = AVAssetImageGenerator(asset: asset)
gen.appliesPreferredTrackTransform = true
gen.maximumSize = CGSize(width: 1024, height: 1024)
var shots: [String] = []
for i in 0..<n {
    let at = CMTime(seconds: dur * (Double(i) + 0.5) / Double(n), preferredTimescale: 600)
    guard let cg = try? gen.copyCGImage(at: at, actualTime: nil),
          let jpg = NSBitmapImageRep(cgImage: cg).representation(using: .jpeg, properties: [.compressionFactor: 0.8]) else { continue }
    let p = "\(a[2])-\(i + 1).jpg"
    if (try? jpg.write(to: URL(fileURLWithPath: p))) != nil { shots.append(p) }
}
let out: [String: Any] = ["seconds": (dur * 10).rounded() / 10, "width": Int(w), "height": Int(h), "made": made, "sound": hasSound, "shots": shots]
print(String(data: try! JSONSerialization.data(withJSONObject: out), encoding: .utf8)!)
