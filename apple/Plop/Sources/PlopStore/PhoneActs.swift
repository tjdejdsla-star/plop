import PlopData

extension Plop {
    /// 카드가 부탁한 일을 폰이 하고 나서 본체에 알린다. `did` 는 방금 한 일로 잠깐 보인다.
    public func finish(_ turn: Turn, op: String, data: JSON, did: String) {
        remark(did)
        act(API.phoneResult(of: turn.need.id, thread: turn.thread, op: op, data: data, error: nil))
    }

    /// 하지 못했다. 카드는 그대로 두어 다시 누를 수 있다.
    public func fail(_ turn: Turn, op: String, why: String) {
        act(API.phoneResult(of: turn.need.id, thread: turn.thread, op: op, data: [:], error: why))
    }
}
