// 새 앱 만들기의 그림 도우미.
//   swift pics.swift icon <그림.svg|png> <만들 자리> ios|mac|web
//   swift pics.swift sheet <만들 그림.png> <사진…>      여러 화면을 한 장에 나란히(한 번에 보기)
import AppKit

func fail(_ s: String) -> Never { FileHandle.standardError.write(Data((s + "\n").utf8)); exit(1) }

func draw(_ w: Int, _ h: Int, opaque: Bool, _ body: (CGContext) -> Void) -> Data {
    let info = opaque ? CGImageAlphaInfo.noneSkipLast : .premultipliedLast
    guard let c = CGContext(data: nil, width: w, height: h, bitsPerComponent: 8, bytesPerRow: 0,
                            space: CGColorSpace(name: CGColorSpace.sRGB)!, bitmapInfo: info.rawValue) else { fail("그림 자리를 못 만들었어요") }
    c.interpolationQuality = .high
    if opaque { c.setFillColor(.white); c.fill(CGRect(x: 0, y: 0, width: w, height: h)) }
    NSGraphicsContext.current = NSGraphicsContext(cgContext: c, flipped: false)
    body(c)
    guard let img = c.makeImage(), let png = NSBitmapImageRep(cgImage: img).representation(using: .png, properties: [:]) else { fail("그림을 못 만들었어요") }
    return png
}

func save(_ d: Data, _ path: String) {
    do { try d.write(to: URL(fileURLWithPath: path)) } catch { fail("저장 실패: \(path)") }
}

let a = Array(CommandLine.arguments.dropFirst())
if a.count == 4, a[0] == "icon" {
    guard let src = NSImage(contentsOfFile: a[1]), src.size.width > 0 else { fail("아이콘 그림을 못 읽었어요: \(a[1])") }
    guard abs(src.size.width - src.size.height) < 1 else { fail("아이콘 그림은 정사각형이어야 해요") }
    func square(_ n: Int) -> Data { draw(n, n, opaque: true) { _ in src.draw(in: NSRect(x: 0, y: 0, width: n, height: n)) } }
    func mac(_ n: Int) -> Data {   // 맥 아이콘은 둥근 네모와 둘레 빈틈까지 그림에 들어 있어야 한다
        draw(n, n, opaque: false) { c in
            let s = CGFloat(n), box = CGRect(x: 0, y: 0, width: s, height: s).insetBy(dx: s * 100 / 1024, dy: s * 100 / 1024)
            c.addPath(CGPath(roundedRect: box, cornerWidth: box.width * 0.2237, cornerHeight: box.width * 0.2237, transform: nil))
            c.clip()
            src.draw(in: box)
        }
    }
    switch a[3] {
    case "ios":
        save(square(1024), a[2] + "/icon-1024.png")
        save(Data(#"{"images":[{"filename":"icon-1024.png","idiom":"universal","platform":"ios","size":"1024x1024"}],"info":{"author":"xcode","version":1}}"#.utf8), a[2] + "/Contents.json")
    case "mac":
        var rows: [String] = []
        for n in [16, 32, 128, 256, 512] { for x in [1, 2] {
            save(mac(n * x), a[2] + "/icon-\(n)@\(x)x.png")
            rows.append(#"{"filename":"icon-\#(n)@\#(x)x.png","idiom":"mac","scale":"\#(x)x","size":"\#(n)x\#(n)"}"#)
        } }
        save(Data((#"{"images":["# + rows.joined(separator: ",") + #"],"info":{"author":"xcode","version":1}}"#).utf8), a[2] + "/Contents.json")
    case "web":
        for n in [180, 192, 512] { save(square(n), a[2] + "/icon-\(n).png") }
    default: fail("ios, mac, web 가운데 하나여야 해요")
    }
} else if a.count >= 3, a[0] == "sheet" {
    let pics = a.dropFirst(2).compactMap { p in NSImageRep(contentsOfFile: p).map { (($0.pixelsWide, $0.pixelsHigh), NSImage(contentsOfFile: p)!, (p as NSString).lastPathComponent.replacingOccurrences(of: ".png", with: "")) } }
    guard !pics.isEmpty else { fail("모을 사진이 없어요") }
    let h: CGFloat = 900, gap: CGFloat = 24, label: CGFloat = 40
    let sizes = pics.map { p -> NSSize in let k = min(h / CGFloat(p.0.1), 1100 / CGFloat(p.0.0), 2); return NSSize(width: CGFloat(p.0.0) * k, height: CGFloat(p.0.1) * k) }
    var at: [NSPoint] = [], x = gap, y = gap, w = gap, row: CGFloat = 0   // y 는 위에서부터. 한 줄이 너무 길면 줄을 바꾼다(작게 줄어 안 보이지 않게)
    for s in sizes {
        if x > gap, x + s.width > 2600 { x = gap; y += row + label + gap; row = 0 }
        at.append(NSPoint(x: x, y: y)); x += s.width + gap; row = max(row, s.height); w = max(w, x)
    }
    let all = y + row + label + gap
    save(draw(Int(w), Int(all), opaque: true) { c in
        c.setFillColor(CGColor(gray: 0.55, alpha: 1)); c.fill(CGRect(x: 0, y: 0, width: w, height: all))
        for ((p, s), o) in zip(zip(pics, sizes), at) {
            p.1.draw(in: NSRect(x: o.x, y: all - o.y - label - s.height, width: s.width, height: s.height))
            (p.2 as NSString).draw(at: NSPoint(x: o.x, y: all - o.y - label + 8), withAttributes: [.font: NSFont.systemFont(ofSize: 20, weight: .medium), .foregroundColor: NSColor.white])
        }
    }, a[1])
} else {
    fail("쓰는 법: icon <그림> <자리> ios|mac|web  ·  sheet <만들 그림> <사진…>")
}
