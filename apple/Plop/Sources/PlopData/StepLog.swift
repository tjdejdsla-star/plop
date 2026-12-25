import Foundation

/// 단계 하나를 펼치면 보일 것: 무엇을 맡았고, 어떻게 됐고, 그때그때 무엇을 남겼는지.
public struct StepLog: Readable, Identifiable {
    /// 몇째 단계인지(0부터).
    public var id: Int
    /// 끝낸 뒤의 한 줄.
    public var summary: String?
    /// 맡긴 말.
    public var body: String?
    /// 멈췄으면 그 까닭.
    public var error: String?
    /// 지금 하는 것.
    public var now: String?
    /// 이 단계 안의 작은 걸음.
    public var inner: [Step]
    public var notes: [JobPage.Note]

    public init?(_ json: JSON) {
        guard let index = json["index"].int else { return nil }
        id = index
        summary = json["summary"].line
        body = json["body"].line
        error = json["error"].line
        now = json["now"].line
        inner = Step.list(json["substeps"])
        notes = JobPage.Note.list(json["notes"])
    }
}

extension JobPage.Note {
    static func list(_ json: JSON) -> [Self] {
        json.list.enumerated().compactMap { index, note in
            let allowed = note["t"].text.flatMap(Allowed.what)
            return (allowed ?? note["t"].line).map { Self(id: index, text: $0, at: note["at"].date, step: note["step"].int, isAllowed: allowed != nil) }
        }
    }
}
