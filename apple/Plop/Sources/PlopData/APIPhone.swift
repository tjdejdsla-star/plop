import Foundation

extension API {
    /// 폰이 한 일의 결과. 읽어 온 것(일정, 연락처)이면 본체가 그것으로 일을 이어 간다.
    public static func phoneResult(of ref: String, thread: Int?, op: String, data: JSON, error: String?) -> Call {
        var body: [String: JSON] = ["ref": .string(ref), "op": .string(op), "ok": .bool(error == nil), "data": data]
        if let thread { body["thread"] = .int(thread) }
        if let error { body["error"] = .string(error) }
        return post("/phone/result", .object(body))
    }
}
