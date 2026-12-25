// 답에 붙일 장소와 사진 살펴보기 (richtalk.py 가 부른다).
// 표준 입력(JSON): {"places": ["찾을 이름"], "map": "지도를 둘 자리(확장자 없이)" 또는 없음, "pics": [["후보 그림 경로"]]}
// 표준 출력(JSON): {"places": [{name, addr, tel, lat, lon, abroad} 또는 null], "map": {light, dark, pins: [{i, x, y}]}, "seen": [[그림마다 see 의 셋]]}
import AppKit
import MapKit
import Vision

struct Ask: Decodable { var places: [String]?; var map: String?; var pics: [[String]]? }

func bare(_ s: String) -> String { s.lowercased().filter { $0.isLetter || $0.isNumber } }

/// 두 이름이 이어서 겹치는 가장 긴 글자 수.
func shared(_ a: String, _ b: String) -> Int {
    let x = Array(a), y = Array(b)
    var best = 0, row = [Int](repeating: 0, count: y.count + 1)
    for i in x.indices {
        var before = 0
        for j in y.indices {
            let keep = row[j + 1]
            row[j + 1] = x[i] == y[j] ? before + 1 : 0
            best = max(best, row[j + 1]); before = keep
        }
    }
    return best
}

/// 찾는 이름과 가장 닮은 곳. 딸린 주차장이나 이름만 스치는 도시는 고르지 않는다.
func pick(_ want: String, _ items: [MKMapItem]) -> MKMapItem? {
    let w = bare(want)
    guard !w.isEmpty else { return nil }
    let side = ["주차장", "정류장", "출구", "화장실", "parking"].filter { !w.contains($0) }
    let scored = items.prefix(8).enumerated().compactMap { k, m -> (Double, MKMapItem)? in
        let n = bare(m.name ?? "")
        guard !n.isEmpty, m.pointOfInterestCategory != .parking, !side.contains(where: n.contains) else { return nil }
        let hit = Double(shared(w, n))
        guard hit >= 2, hit / Double(w.count) >= 0.5 else { return nil }
        return (hit / Double(w.count) + hit / Double(n.count) - Double(k) * 0.04, m)
    }
    return scored.max { $0.0 < $1.0 }?.1
}

let KOREA = MKCoordinateRegion(center: .init(latitude: 36.5, longitude: 127.8), span: .init(latitudeDelta: 6, longitudeDelta: 6))

func find(_ name: String, in region: MKCoordinateRegion = KOREA) async -> MKMapItem? {
    let r = MKLocalSearch.Request()
    r.naturalLanguageQuery = name
    r.region = region
    guard let got = try? await MKLocalSearch(request: r).start() else { return nil }
    return pick(name, got.mapItems)
}

/// 함께 적은 곳들은 대개 가까이 있다. 혼자 멀리 떨어진 것은 이름만 같은 다른 곳일 수 있으니 나머지의 가운데 둘레에서 한 번 더 찾아본다.
func gather(_ hits: inout [MKMapItem?], _ names: [String]) async {
    let at = hits.compactMap { $0?.placemark.coordinate }
    guard at.count >= 3 else { return }
    let mid = CLLocationCoordinate2D(latitude: at.map(\.latitude).sorted()[at.count / 2], longitude: at.map(\.longitude).sorted()[at.count / 2])
    let far = { (m: MKMapItem) in MKMapPoint(m.placemark.coordinate).distance(to: MKMapPoint(mid)) > 60_000 }
    let lone = hits.indices.filter { hits[$0].map(far) ?? false }
    guard lone.count * 2 < at.count else { return }
    for i in lone {
        if let m = await find(names[i], in: .init(center: mid, latitudinalMeters: 40_000, longitudinalMeters: 40_000)), !far(m) { hits[i] = m }
    }
}

func told(_ m: MKMapItem) -> [String: Any] {
    let p = m.placemark, c = p.coordinate
    let near = p.isoCountryCode == "KR"
    // 우리나라는 한 줄 주소에서 나라 이름과 우편번호만 뺀다: 구 이름은 그 글에만 있다
    var addr = p.title ?? ""
    if near {
        addr = addr.replacingOccurrences(of: #"대한민국|\b\d{5}\b|,\s*$"#, with: "", options: .regularExpression)
            .replacingOccurrences(of: #"(특별시|광역시|특별자치시)(?=\s)"#, with: "", options: .regularExpression)
    } else {
        addr = [[p.subThoroughfare, p.thoroughfare].compactMap { $0 }.joined(separator: " "), p.locality ?? "", p.country ?? ""].filter { !$0.isEmpty }.joined(separator: ", ")
    }
    addr = addr.split(whereSeparator: \.isWhitespace).joined(separator: " ").trimmingCharacters(in: CharacterSet(charactersIn: " ,"))
    var tel = m.phoneNumber ?? ""
    if near, tel.hasPrefix("+82") { 
        tel = tel.dropFirst(3).trimmingCharacters(in: CharacterSet(charactersIn: " -").union(.whitespaces))
        if tel.range(of: #"^1[5-9]"#, options: .regularExpression) == nil { tel = "0" + tel }   // 1588 같은 대표 번호에는 0 이 없다
    }
    return ["name": m.name ?? "", "addr": addr, "tel": tel.replacingOccurrences(of: " ", with: "-"),
            "lat": c.latitude, "lon": c.longitude, "abroad": !near]
}

@MainActor func snap(_ pts: [(Int, CLLocationCoordinate2D)], _ out: String) async -> [String: Any]? {
    var box = MKMapRect.null
    for p in pts { box = box.union(MKMapRect(origin: MKMapPoint(p.1), size: .init(width: 0, height: 0))) }
    let per = MKMapPointsPerMeterAtLatitude(pts[0].1.latitude)
    var w = max(box.width * 1.36, 3600 * per), h = max(box.height * 1.6, 1800 * per)
    if w < h * 2 { w = h * 2 } else { h = w / 2 }
    let area = MKMapRect(x: box.midX - w / 2, y: box.midY - h / 2, width: w, height: h)
    func shot(_ dark: Bool) async -> (String, [[String: Any]])? {
        let o = MKMapSnapshotter.Options()
        o.mapRect = area; o.size = .init(width: 420, height: 210); o.mapType = .mutedStandard
        o.appearance = NSAppearance(named: dark ? .darkAqua : .aqua); o.pointOfInterestFilter = .excludingAll
        guard let s = try? await MKMapSnapshotter(options: o).start(), let cg = s.image.cgImage(forProposedRect: nil, context: nil, hints: nil) else { return nil }
        // plop 화면은 무채색이다
        guard let g = CGContext(data: nil, width: cg.width, height: cg.height, bitsPerComponent: 8, bytesPerRow: 0, space: CGColorSpaceCreateDeviceGray(), bitmapInfo: 0) else { return nil }
        g.draw(cg, in: CGRect(x: 0, y: 0, width: cg.width, height: cg.height))
        let to = out + (dark ? "-dark.png" : "-light.png")
        guard let made = g.makeImage(), let png = NSBitmapImageRep(cgImage: made).representation(using: .png, properties: [:]),
              (try? png.write(to: URL(fileURLWithPath: to), options: .atomic)) != nil else { return nil }
        return (to, pts.map { p in
            let q = s.point(for: p.1)   // Mac 의 그림은 아래에서부터 센다
            return ["i": p.0, "x": Double(q.x / 420), "y": Double(1 - q.y / 210)]
        })
    }
    async let l = shot(false), d = shot(true)
    guard let a = await l, let b = await d else { return nil }
    return ["light": a.0, "dark": b.0, "pins": a.1]
}

/// 그림 하나를 보고 [글자가 덮은 넓이, 사진이 아닌 정도(화면 갈무리·문서·무엇인지 모를 그림), 풍경보다 사람이 앞서는 정도]
func see(_ path: String) -> [Double] {
    let text = VNDetectTextRectanglesRequest(), what = VNClassifyImageRequest()   // 어느 말인지 몰라도 글자 자리는 안다
    guard (try? VNImageRequestHandler(url: URL(fileURLWithPath: path)).perform([text, what])) != nil else { return [1, 1, 0] }
    let area = (text.results ?? []).reduce(0) { $0 + Double($1.boundingBox.width * $1.boundingBox.height) }
    var sure: [String: Double] = [:], top = 0.0
    for r in what.results ?? [] { sure[r.identifier] = Double(r.confidence); top = max(top, Double(r.confidence)) }
    let most = { (names: [String]) in names.compactMap { sure[$0] }.max() ?? 0 }
    return [min(1, area), max(most(["document", "screenshot"]), 1 - min(1, top * 2)), max(0, most(["people"]) - most(["outdoor", "structure", "interior_room", "plant"]))]
}

@MainActor func run() async {
    guard let ask = try? JSONDecoder().decode(Ask.self, from: FileHandle.standardInput.readDataToEndOfFile()) else { exit(2) }
    let names = ask.places ?? [], pics = ask.pics ?? []
    async let seen: [[[Double]]] = Task.detached {
        let flat = pics.flatMap { $0 }
        var score = [[Double]](repeating: [1, 1, 0], count: flat.count)
        score.withUnsafeMutableBufferPointer { p in
            nonisolated(unsafe) let q = p
            DispatchQueue.concurrentPerform(iterations: flat.count) { q[$0] = see(flat[$0]) }
        }
        var at = 0
        return pics.map { row in defer { at += row.count }; return Array(score[at..<(at + row.count)]) }
    }.value
    var hits = [MKMapItem?](repeating: nil, count: names.count)
    await withTaskGroup(of: (Int, MKMapItem?).self) { g in
        for (i, n) in names.enumerated() { g.addTask { (i, await find(n)) } }
        for await (i, m) in g { hits[i] = m }
    }
    await gather(&hits, names)
    var out: [String: Any] = ["places": hits.map { m -> Any in m.map(told) ?? NSNull() }]
    let pts = hits.enumerated().compactMap { i, m in m.map { (i, $0.placemark.coordinate) } }
    if let to = ask.map, !pts.isEmpty, let m = await snap(pts, to) { out["map"] = m }
    out["seen"] = await seen
    FileHandle.standardOutput.write((try? JSONSerialization.data(withJSONObject: out)) ?? Data("{}".utf8))
    exit(0)
}

Task { await run() }
RunLoop.main.run()
