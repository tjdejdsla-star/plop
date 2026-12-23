import Foundation

/// 옛 plop 에서 가져온 것, 또는 미리 보기면 가져올 것.
public struct Moving: Readable {
    /// 무엇이 몇 개. 이름들과 덧붙일 말은 있을 때만.
    public struct Line: Sendable, Equatable, Identifiable {
        public let id: Int
        public var what: String
        public var count: Int
        public var names: [String]
        public var note: String?
    }

    public var isPreview: Bool
    /// 옛 기록에 마지막으로 적힌 때.
    public var until: Date?
    /// 옛 plop 이 아직 켜져 있다.
    public var isOldAwake: Bool
    /// 옛 기록이 깨져 백업에서 읽었으면 그 백업을 만든 때.
    public var backup: Date?
    public var brought: [Line]
    /// 두 번 하지 않게 꺼 둔 것.
    public var off: [Line]
    public var left: [Line]
    /// 사람이 다시 넣어야 하는 것(열쇠).
    public var again: [Line]
    public var hurt: [Line]
    /// 이제 할 일.
    public var next: [String]
    /// 새 plop 을 다시 켜야 끝난다.
    public var needsRestart: Bool
    /// 여기에 이미 기록이 있으면 그 까닭. 바꾸겠다고 해야 가져온다.
    public var taken: String?
    /// 지난 결과를 둔 작업 폴더를 찾지 못했다.
    public var needsWork: Bool

    public init?(_ json: JSON) {
        guard json["brought"].list.isEmpty == false || json["next"] != .null else { return nil }
        isPreview = json["dry"].on
        until = json["until"].date
        isOldAwake = json["awake"].on
        backup = json["backup"].date
        brought = Self.lines(json["brought"])
        off = Self.lines(json["off"])
        left = Self.lines(json["left"])
        again = Self.lines(json["again"])
        hurt = Self.lines(json["hurt"])
        next = json["next"].list.compactMap(\.line)
        needsRestart = json["restart"].on
        taken = json["taken"].line
        needsWork = json["need_work"].on
    }

    private static func lines(_ json: JSON) -> [Line] {
        json.list.enumerated().compactMap { i, line in
            line["what"].line.map { Line(id: i, what: $0, count: line["n"].int ?? 0, names: line["names"].texts, note: line["say"].line) }
        }
    }
}

extension API {
    /// 어디서 어떻게 가져올지.
    public struct Move: Sendable, Hashable {
        /// 받아 깐 옛 plop 이 자료를 두던 자리.
        public static let usual = "~/Library/Application Support/plop/data"

        public var folder: String
        /// 결과를 둔 작업 폴더. 옛 설정에 적혀 있지 않을 때만.
        public var work: String?
        /// 여기에 있던 기록을 따로 남겨 두고 바꾼다.
        public var replaces = false

        public init(from folder: String = usual, work: String? = nil, replaces: Bool = false) {
            (self.folder, self.work, self.replaces) = (folder, work, replaces)
        }
    }

    /// `looks` 면 무엇이 올지 보기만 한다. 기록이 많으면 몇십 초 걸린다.
    public static func move(_ move: Move, looks: Bool) -> Query<Moving> {
        Query(
            post(
                "/internal/moving",
                ["from": .string(move.folder), "work": JSON(move.work), "over": .bool(move.replaces), "dry": .bool(looks)],
                patience: looks ? 120 : 900))
    }

    /// 이어 둔 폰과 연결 열쇠만 넘겨받는다. 옛 plop 을 끈 뒤에.
    public static func movePhones(from folder: String, looks: Bool) -> Query<Moving> {
        Query(post("/internal/moving/phones", ["from": .string(folder), "dry": .bool(looks)], patience: 60))
    }
}
