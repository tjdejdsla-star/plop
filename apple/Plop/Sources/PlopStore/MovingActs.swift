import PlopData

extension Plop {
    /// 옛 plop 에서 무엇이 올지 본다. 아무것도 바꾸지 않는다.
    public func look(at move: API.Move) async throws(Fault) -> Moving { try await wire.ask(API.move(move, looks: true)) }
    public func bring(_ move: API.Move) async throws(Fault) -> Moving { try await wire.ask(API.move(move, looks: false)) }

    /// 옛 plop 에 이어 둔 폰의 이름들. 없거나 볼 수 없으면 빈 목록.
    public func oldPhones(in folder: String) async -> [String] {
        (try? await wire.ask(API.movePhones(from: folder, looks: true)))?.brought.flatMap(\.names) ?? []
    }
    public func bringPhones(from folder: String) async throws(Fault) -> Moving { try await wire.ask(API.movePhones(from: folder, looks: false)) }
}
