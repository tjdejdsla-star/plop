// plop-places: 답에 붙일 곳의 주소와 지도 그림을 이 Mac 의 지도에서 찾고, 후보 사진의 속을 본다. core/src/rich/spot.rs 가 부른다.
//   표준 입력  {"places": ["찾을 이름"], "map": "지도를 둘 자리(확장자 없이)", "pics": [["그림의 자리"]]}
//   표준 출력  {"places": [{name, addr, tel, lat, lon, abroad} | null], "map": {light, dark, pins: [{i, x, y}]}, "seen": [[[글자, 딴것, 사람]]]}
import AppKit
import MapKit
import Vision

struct Ask: Decodable {
    var places: [String]?
    var map: String?
    var pics: [[String]]?
}

// ---------------------------------------------------------------- 곳 찾기
enum Places {
    static let korea = MKCoordinateRegion(center: .init(latitude: 36.5, longitude: 127.8), span: .init(latitudeDelta: 6, longitudeDelta: 6))
    /// 찾는 곳에 딸린 것이지 그곳이 아니다
    static let attached = ["주차장", "정류장", "출구", "화장실", "parking"]

    static func all(_ names: [String]) async -> [MKMapItem?] {
        var found = [MKMapItem?](repeating: nil, count: names.count)
        await withTaskGroup(of: (Int, MKMapItem?).self) { group in
            for (i, name) in names.enumerated() { group.addTask { (i, await one(name, near: korea)) } }
            for await (i, item) in group { found[i] = item }
        }
        await regather(&found, names)
        return found
    }

    static func one(_ name: String, near region: MKCoordinateRegion) async -> MKMapItem? {
        let request = MKLocalSearch.Request()
        request.naturalLanguageQuery = name
        request.region = region
        let items = try? await MKLocalSearch(request: request).start().mapItems
        return likest(name, items ?? [])
    }

    /// 이름이 가장 닮은 곳. 이름만 스치는 도시나 딸린 주차장은 고르지 않는다.
    static func likest(_ name: String, _ items: [MKMapItem]) -> MKMapItem? {
        let want = letters(name)
        let skip = attached.filter { !want.contains($0) }
        var best: (score: Double, item: MKMapItem)?
        for (rank, item) in items.prefix(8).enumerated() where item.pointOfInterestCategory != .parking {
            let got = letters(item.name ?? "")
            let same = Double(overlap(Array(want), Array(got)))
            guard same >= 2, same * 2 >= Double(want.count), !skip.contains(where: got.contains) else { continue }
            let score = same / Double(want.count) + same / Double(got.count) - Double(rank) * 0.04
            if score > best?.score ?? 0 { best = (score, item) }
        }
        return best?.item
    }

    static func letters(_ s: String) -> String { s.lowercased().filter { $0.isLetter || $0.isNumber } }

    /// 두 이름에 함께 든 가장 긴 토막의 글자 수.
    static func overlap(_ a: [Character], _ b: [Character]) -> Int {
        var best = 0
        for i in a.indices {
            for j in b.indices {
                var n = 0
                while i + n < a.count, j + n < b.count, a[i + n] == b[j + n] { n += 1 }
                best = max(best, n)
            }
        }
        return best
    }

    /// 함께 적은 곳들은 대개 가까이 있다. 혼자 먼 것은 이름만 같은 딴 곳일 수 있어 나머지의 가운데 둘레에서 한 번 더 찾는다.
    static func regather(_ found: inout [MKMapItem?], _ names: [String]) async {
        let spots = found.compactMap { $0?.placemark.coordinate }
        guard spots.count >= 3 else { return }
        let half = spots.count / 2
        let middle = CLLocationCoordinate2D(latitude: spots.map(\.latitude).sorted()[half], longitude: spots.map(\.longitude).sorted()[half])
        func far(_ item: MKMapItem) -> Bool { MKMapPoint(item.placemark.coordinate).distance(to: MKMapPoint(middle)) > 60_000 }
        let alone = found.indices.filter { found[$0].map(far) ?? false }
        guard alone.count * 2 < spots.count else { return }
        let around = MKCoordinateRegion(center: middle, latitudinalMeters: 40_000, longitudinalMeters: 40_000)
        for i in alone {
            if let nearer = await one(names[i], near: around), !far(nearer) { found[i] = nearer }
        }
    }

    static func told(_ item: MKMapItem) -> [String: Any] {
        let mark = item.placemark
        let home = mark.isoCountryCode == "KR"
        return ["name": item.name ?? "", "addr": home ? korean(mark.title ?? "") : foreign(mark), "tel": phone(item.phoneNumber ?? "", home),
                "lat": mark.coordinate.latitude, "lon": mark.coordinate.longitude, "abroad": !home]
    }

    /// 한 줄 주소에서 나라 이름과 우편번호만 뺀다. 구 이름은 그 글에만 있다.
    static func korean(_ title: String) -> String {
        let short = title.replacingOccurrences(of: #"대한민국|\b\d{5}\b"#, with: "", options: .regularExpression)
            .replacingOccurrences(of: #"(특별시|광역시|특별자치시)(?=\s)"#, with: "", options: .regularExpression)
        return trim(short.split(whereSeparator: \.isWhitespace).joined(separator: " "))
    }

    static func foreign(_ mark: MKPlacemark) -> String {
        let street = [mark.subThoroughfare, mark.thoroughfare].compactMap { $0 }.joined(separator: " ")
        return trim([street, mark.locality ?? "", mark.country ?? ""].filter { !$0.isEmpty }.joined(separator: ", "))
    }

    static func phone(_ raw: String, _ home: Bool) -> String {
        var tel = raw
        if home, tel.hasPrefix("+82") {
            tel = trim(String(tel.dropFirst(3)))
            // 1588 같은 대표 번호에는 앞에 0 이 없다
            if tel.range(of: #"^1[5-9]"#, options: .regularExpression) == nil { tel = "0" + tel }
        }
        return tel.split(whereSeparator: \.isWhitespace).joined(separator: "-")
    }

    static func trim(_ s: String) -> String { s.trimmingCharacters(in: CharacterSet(charactersIn: ",-").union(.whitespaces)) }
}

// ---------------------------------------------------------------- 지도 그림
@MainActor enum Drawing {
    static let size = NSSize(width: 420, height: 210)

    /// 밝은 것과 어두운 것 한 벌. 핀은 그리지 않고 자리(0~1, 왼쪽 위부터)만 준다: 화면이 얹는다.
    static func both(_ spots: [(i: Int, at: CLLocationCoordinate2D)], to stem: String) async -> [String: Any]? {
        let area = frame(spots.map(\.at))
        async let day = one(area, dark: false, to: stem + "-light.png")
        async let night = one(area, dark: true, to: stem + "-dark.png")
        guard let drawn = await day, await night != nil else { return nil }
        let pins = spots.map { spot -> [String: Any] in
            let p = drawn.point(for: spot.at) // Mac 의 그림은 아래에서부터 센다
            return ["i": spot.i, "x": Double(p.x / size.width), "y": Double(1 - p.y / size.height)]
        }
        return ["light": stem + "-light.png", "dark": stem + "-dark.png", "pins": pins]
    }

    /// 모두 들어오고 둘레가 남는 자리. 한 곳뿐이어도 동네는 보이게.
    static func frame(_ spots: [CLLocationCoordinate2D]) -> MKMapRect {
        let box = spots.map { MKMapRect(origin: MKMapPoint($0), size: .init(width: 0, height: 0)) }.reduce(MKMapRect.null) { $0.union($1) }
        let meter = MKMapPointsPerMeterAtLatitude(spots[0].latitude)
        let tall = max(box.height * 1.6, 1800 * meter, box.width * 1.36 / 2)
        return MKMapRect(x: box.midX - tall, y: box.midY - tall / 2, width: tall * 2, height: tall)
    }

    static func one(_ area: MKMapRect, dark: Bool, to path: String) async -> MKMapSnapshotter.Snapshot? {
        let options = MKMapSnapshotter.Options()
        options.mapRect = area
        options.size = size
        options.mapType = .mutedStandard
        options.pointOfInterestFilter = .excludingAll
        options.appearance = NSAppearance(named: dark ? .darkAqua : .aqua)
        guard let shot = try? await MKMapSnapshotter(options: options).start(), let png = gray(shot.image),
              (try? png.write(to: URL(fileURLWithPath: path), options: .atomic)) != nil else { return nil }
        return shot
    }

    /// plop 화면은 무채색이다.
    static func gray(_ image: NSImage) -> Data? {
        guard let from = image.cgImage(forProposedRect: nil, context: nil, hints: nil),
              let to = CGContext(data: nil, width: from.width, height: from.height, bitsPerComponent: 8, bytesPerRow: 0,
                                 space: CGColorSpaceCreateDeviceGray(), bitmapInfo: 0) else { return nil }
        to.draw(from, in: CGRect(x: 0, y: 0, width: from.width, height: from.height))
        return to.makeImage().flatMap { NSBitmapImageRep(cgImage: $0).representation(using: .png, properties: [:]) }
    }
}

// ---------------------------------------------------------------- 사진 보기
/// [글자가 덮은 넓이, 사진이 아닌 정도(화면 갈무리, 문서, 무엇인지 모를 그림), 풍경보다 사람이 앞서는 정도]. 0~1, 클수록 붙이기 나쁘다.
func look(_ path: String) -> [Double] {
    let words = VNDetectTextRectanglesRequest(), kinds = VNClassifyImageRequest() // 어느 나라 말이든 글자의 자리는 안다
    guard (try? VNImageRequestHandler(url: URL(fileURLWithPath: path)).perform([words, kinds])) != nil else { return [1, 1, 0] }
    let covered = (words.results ?? []).map { Double($0.boundingBox.width * $0.boundingBox.height) }.reduce(0, +)
    let sure = Dictionary((kinds.results ?? []).map { ($0.identifier, Double($0.confidence)) }, uniquingKeysWith: max)
    func most(_ names: String...) -> Double { names.compactMap { sure[$0] }.max() ?? 0 }
    let unknown = 1 - min(1, (sure.values.max() ?? 0) * 2)
    return [min(1, covered), max(most("document", "screenshot"), unknown), max(0, most("people") - most("outdoor", "structure", "interior_room", "plant"))]
}

func lookAll(_ rows: [[String]]) -> [[[Double]]] {
    let flat = rows.flatMap { $0 }
    let lock = NSLock()
    var seen = [String: [Double]]()
    DispatchQueue.concurrentPerform(iterations: flat.count) { i in
        let one = look(flat[i])
        lock.withLock { seen[flat[i]] = one }
    }
    return rows.map { $0.map { seen[$0] ?? [1, 1, 0] } }
}

// ----------------------------------------------------------------
@MainActor func run() async {
    guard let ask = try? JSONDecoder().decode(Ask.self, from: FileHandle.standardInput.readDataToEndOfFile()) else { exit(2) }
    var out: [String: Any] = [:]
    if let names = ask.places, !names.isEmpty {
        let found = await Places.all(names)
        out["places"] = found.map { $0.map(Places.told) as Any? ?? NSNull() }
        let spots = found.enumerated().compactMap { i, item in item.map { (i: i, at: $0.placemark.coordinate) } }
        if let stem = ask.map, !spots.isEmpty, let map = await Drawing.both(spots, to: stem) { out["map"] = map }
    }
    if let pics = ask.pics { out["seen"] = lookAll(pics) }
    guard let told = try? JSONSerialization.data(withJSONObject: out) else { exit(1) }
    FileHandle.standardOutput.write(told)
    exit(0)
}

Task { await run() }
RunLoop.main.run()
