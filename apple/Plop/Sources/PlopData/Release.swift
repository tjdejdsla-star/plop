import Foundation

/// 판 번호. 미리 보기(3.1.0-preview.10)는 같은 번호의 정식 판보다 앞이다.
public struct Version: Sendable, Hashable, Comparable, CustomStringConvertible {
    public let description: String
    private let base: [Int]
    private let isFull: Bool
    private let turn: Int

    public init(_ text: String) {
        let text = String(text.trimmingCharacters(in: .whitespaces).drop { $0 == "v" })
        description = text
        let halves = text.split(separator: "-", maxSplits: 1)
        let numbers = (halves.first ?? "").split(separator: ".").prefix(3).map { Int($0) ?? 0 }
        base = numbers + Array(repeating: 0, count: 3 - numbers.count)
        isFull = halves.count < 2
        turn = halves.count < 2 ? 0 : halves[1].split(separator: ".").last.flatMap { Int($0) } ?? 0
    }

    public var isPreview: Bool { !isFull }

    public static func < (left: Version, right: Version) -> Bool {
        if left.base != right.base { return left.base.lexicographicallyPrecedes(right.base) }
        if left.isFull != right.isFull { return right.isFull }
        return left.turn < right.turn
    }
}

/// 받을 수 있는 Mac 앱의 새 판.
public struct Release: Sendable, Equatable {
    public var version: Version
    /// 무엇이 달라졌는지.
    public var notes: String
    public var url: URL
    public var size: Int
    /// 받은 것이 올린 것과 같은지 견주는 표(SHA-256).
    public var digest: String
    public var at: Date?

    /// 올려 둔 것들 가운데 가장 높은 판. 목록은 만든 차례가 아닐 때가 있어 번호로 고른다.
    /// 윈도우 파일만 올라온 것과, 견줄 표가 없는 것은 없는 것으로 친다.
    public static func newest(in all: JSON, takesPreview: Bool) -> Release? {
        all.list.filter { !$0["draft"].on && (takesPreview || !$0["prerelease"].on) }.compactMap(Self.init(posted:)).max { $0.version < $1.version }
    }

    private init?(posted: JSON) {
        for file in posted["assets"].list {
            // 판 번호는 이름표가 아니라 파일의 이름에서 읽는다
            guard let name = file["name"].text, let version = Self.version(in: name), file["state"].text ?? "uploaded" == "uploaded",
                let url = file["browser_download_url"].text.flatMap(URL.init(string:)), url.scheme == "https",
                let digest = file["digest"].text, digest.hasPrefix("sha256:"), digest.count == 71
            else { continue }
            self.version = version
            notes = String((posted["body"].text ?? "").prefix(4000))
            self.url = url
            size = file["size"].int ?? 0
            self.digest = String(digest.dropFirst(7)).lowercased()
            at = posted["published_at"].text.flatMap { try? Date($0, strategy: .iso8601) }
            return
        }
        return nil
    }

    /// `plop-3.1.0.dmg`, `plop-3.1.0-preview.2.dmg`
    static func version(in name: String) -> Version? {
        name.wholeMatch(of: /plop-(\d{1,9}\.\d{1,9}\.\d{1,9}(?:-(?:preview|alpha|beta|rc)(?:\.\d{1,9})?)?)\.dmg/).map { Version(String($0.1)) }
    }
}

/// 새 판을 언제 저절로 올릴지. 화면에 아무도 없고 하는 일도 없을 때만 바꾼다.
public struct UpdatePlan: Sendable, Equatable {
    /// 밤에 저절로. 아니면 있다고만 말한다.
    public var isAuto: Bool
    public var takesPreview: Bool
    /// 나온 지 이만큼 지난 것만. 막 나온 판의 탈을 피한다.
    public var delay: Int

    public init(isAuto: Bool = true, takesPreview: Bool = false, delay: Int = 2) {
        self.isAuto = isAuto
        self.takesPreview = takesPreview
        self.delay = delay
    }

    /// `shunned` 는 되돌렸거나 한 번 올리다 안 된 판.
    public func isDue(_ release: Release, now: Date, calendar: Calendar = .current, isBusy: Bool, shunned: Set<String>) -> Bool {
        guard isAuto, !isBusy, (2..<5).contains(calendar.component(.hour, from: now)), !shunned.contains(release.version.description) else { return false }
        guard let at = release.at else { return true }
        return now.timeIntervalSince(at) >= Double(delay) * 86_400
    }
}

extension API {
    /// 문이 열렸는지. 살아 있으면 바로 답한다.
    public static let health = Call(.get, "/health", patience: 3)
    /// 이 화면을 보고 있다. 본체는 그동안 폰을 울리지 않는다.
    public static func looking(from device: String, isVisible: Bool, thread: Int?) -> Call {
        post("/presence", ["device": .string(device), "app": "mac", "visible": .bool(isVisible), "thread": JSON(thread)], patience: 5)
    }
    /// 바꾸기 전에 한 벌 남긴다.
    public static func backup(why: String) -> Call { post("/backup", ["why": .string(why)], patience: 120) }
    /// 첫 실행을 다시 본다.
    public static let resetFirstRun = post("/firstrun/reset")
}
