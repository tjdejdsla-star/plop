import Foundation

/// 누른 것에 본체가 한 답. 카드든 합치기든 예약이든 어느 단추나 같은 칸으로 말한다.
/// 안 된다는 답(`ok: false`)은 여기까지 오지 않고 `Fault` 가 된다.
public struct Echo: Readable {
    /// 아래에 잠깐 띄울 말.
    public var line: String?
    /// 방금 한 것을 되돌리는 것.
    public var undo: Call?
    /// 몇 초 뒤에 하기로 했다.
    public var hold: Need.Hold?
    /// 여럿을 한 번에 답했을 때 정말로 답이 된 물음들.
    public var decided: [Int]?

    public init(_ json: JSON) {
        line = json["say"].line
        undo = API.given(path: json["undo"]["path"].text, body: json["undo"]["body"])
        hold = json["hold"].one()
        if case .array(let ids) = json["decided"] { decided = ids.compactMap(\.ref) }
    }
}
