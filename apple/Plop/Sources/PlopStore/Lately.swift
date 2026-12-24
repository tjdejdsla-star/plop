import Foundation

/// "최근 스크린샷 3장 보고 …" 처럼 요즘 찍은 그림을 가리키는 말에서 읽은 것. 아이폰은 이만큼 사진첩에서 찾아 붙인다.
public nonisolated struct Lately: Equatable, Sendable {
    public let count: Int
    /// 스크린샷만. 아니면 찍은 사진까지.
    public let isShot: Bool
    /// 때를 말했으면 그 뒤에 찍힌 것만.
    public let since: Date?

    private static let shot = #"스크린\s*샷|캡처|캡쳐|화면\s*찍"#
    private static let cue = #"최근|방금|아까|오늘|어제|마지막|요즘|찍은|찍어\s*[둔놓]|캡처한|캡쳐한|캡[처쳐]해\s*[둔놓]|참고|\d\s*(장|개)|[한두세네]\s*장"#
    private static let photo = #"(최근|방금|아까|오늘|어제).{0,8}(찍은|받은)?\s*(사진|이미지)|찍은\s*(사진|이미지)"#
    private static let many = #"(스크린\s*샷|캡처|캡쳐|사진)\s*(들|중|가운데)|캡처한\s*(거|것)|전부|모두|다\s"#

    /// 가리키는 것이 없으면 nil. 몇 장인지 말하지 않았으면 다섯.
    public init?(_ words: String, now: Date = .now, calendar: Calendar = .current) {
        let words = words.precomposedStringWithCanonicalMapping.split(whereSeparator: \.isWhitespace).joined(separator: " ")
        isShot = words.has(Self.shot)
        guard isShot && words.has(Self.cue) || words.has(Self.photo) else { return nil }
        count = max(1, min(Self.number(words) ?? (words.has(Self.many) ? Attach.most : 5), Attach.most))
        since = Self.start(words, now, calendar)
    }

    private static func number(_ words: String) -> Int? {
        let words = words.replacingOccurrences(of: #"\d+\s*일\s*전"#, with: "", options: .regularExpression)
        for near in [#"\d+\s*(장|개|컷)"#, #"(스크린\s*샷|캡처|캡쳐|사진)\s*\d+(?!\d*\s*[일월년시분])"#] {
            if let found = words.found(near), let digits = found.found(#"\d+"#) { return Int(digits) }
        }
        let names = ["한": 1, "두": 2, "세": 3, "네": 4, "다섯": 5, "여섯": 6, "일곱": 7, "여덟": 8, "아홉": 9, "열": 10]
        return words.found(#"(한|두|세|네|다섯|여섯|일곱|여덟|아홉|열)\s*(장|개)"#).flatMap { found in names.first { found.hasPrefix($0.key) }?.value }
    }

    private static func start(_ words: String, _ now: Date, _ calendar: Calendar) -> Date? {
        let today = calendar.startOfDay(for: now)
        func ago(_ days: Int) -> Date? { calendar.date(byAdding: .day, value: -days, to: today) }
        if words.has("오늘|방금|아까") { return today }
        if words.has("어제") { return ago(1) }
        if words.has("그제|그저께") { return ago(2) }
        // 한 주는 월요일부터
        let weekday = (calendar.component(.weekday, from: today) + 5) % 7
        if words.has(#"이번\s*주"#) { return ago(weekday) }
        if words.has(#"[지저][난번]\s*주"#) { return ago(weekday + 7) }
        let month = calendar.dateInterval(of: .month, for: today)?.start
        if words.has(#"이번\s*달"#) { return month }
        if words.has(#"[지저][난번]\s*달"#) { return month.flatMap { calendar.date(byAdding: .month, value: -1, to: $0) } }
        return words.found(#"\d+\s*일\s*전"#)?.found(#"\d+"#).flatMap(Int.init).flatMap(ago)
    }
}

private nonisolated extension String {
    func has(_ pattern: String) -> Bool { range(of: pattern, options: .regularExpression) != nil }
    func found(_ pattern: String) -> String? { range(of: pattern, options: .regularExpression).map { String(self[$0]) } }
}

#if os(iOS)
import Photos
import UniformTypeIdentifiers

public nonisolated extension Lately {
    /// 사진첩에서 가장 최근 것부터 찾아 온다. 볼 수 없으면 nil. 처음 한 번은 iOS 가 묻는다.
    @concurrent func find(most room: Int) async -> [Attached]? {
        var status = PHPhotoLibrary.authorizationStatus(for: .readWrite)
        if status == .notDetermined { status = await PHPhotoLibrary.requestAuthorization(for: .readWrite) }
        guard status == .authorized || status == .limited else { return nil }
        var out: [Attached] = []
        for photo in photos(min(count, room)) {
            guard let (data, type) = await Self.open(photo), var one = try? await Attach.picture(data, type: type, named: "\(say("사진")).jpg") else { continue }
            one.isFound = true
            out.append(one)
        }
        return out
    }

    private func photos(_ most: Int) -> [PHAsset] {
        let how = PHFetchOptions()
        how.sortDescriptors = [NSSortDescriptor(key: "creationDate", ascending: false)]
        how.fetchLimit = most
        var rules = [NSPredicate(format: "mediaType == %d", PHAssetMediaType.image.rawValue)]
        if isShot { rules.append(NSPredicate(format: "(mediaSubtypes & %d) != 0", PHAssetMediaSubtype.photoScreenshot.rawValue)) }
        if let since { rules.append(NSPredicate(format: "creationDate >= %@", since as NSDate)) }
        how.predicate = NSCompoundPredicate(andPredicateWithSubpredicates: rules)
        let found = PHAsset.fetchAssets(with: .image, options: how)
        return found.objects(at: IndexSet(integersIn: 0..<found.count))
    }

    /// iCloud 에만 있으면 받아 온다.
    private static func open(_ photo: PHAsset) async -> (Data, UTType)? {
        let how = PHImageRequestOptions()
        how.isNetworkAccessAllowed = true
        how.deliveryMode = .highQualityFormat
        return await withCheckedContinuation { done in
            PHImageManager.default().requestImageDataAndOrientation(for: photo, options: how) { data, type, _, _ in
                done.resume(returning: data.map { ($0, type.flatMap { UTType($0) } ?? .jpeg) })
            }
        }
    }
}
#endif
