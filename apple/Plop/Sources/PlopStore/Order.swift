import PlopData

/// 같은 것을 두고 누른 것은 누른 차례대로 하나씩 보낸다. 잇달아 켜고 끈 것이 거꾸로 닿지 않게.
/// 다른 것끼리는 서로 기다리지 않는다.
final class Order {
    private var last: [String: (id: Int, task: Task<Bool, Never>)] = [:]
    private var count = 0

    func add(_ call: Call, _ send: @escaping () async -> Bool) -> Task<Bool, Never> {
        let subject = Self.subject(of: call)
        let before = last[subject]?.task
        count += 1
        let id = count
        let task = Task {
            _ = await before?.value
            let done = await send()
            if last[subject]?.id == id { last[subject] = nil }
            return done
        }
        last[subject] = (id, task)
        return task
    }

    /// 지금까지 누른 것을 다 보낼 때까지.
    func finish() async {
        for (_, task) in last.values { _ = await task.value }
    }

    /// 무엇에 대한 것인가. "/threads/12/pin" 은 "threads/12", 번호가 없으면 첫 칸까지만("permissions").
    static func subject(of call: Call) -> String {
        let parts = call.path.split(whereSeparator: { $0 == "/" || $0 == "?" })
        guard let first = parts.first else { return "" }
        return parts.count > 1 && parts[1].allSatisfy(\.isNumber) ? "\(first)/\(parts[1])" : String(first)
    }
}
