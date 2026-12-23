import Foundation
import PlopData
import PlopStore

/// 말로 불렀을 때의 일과 답. 귀로 듣는 말이라 짧게 한다.
public nonisolated enum Spoken {
    /// 한 줄을 맡기고, 곧 답이 오면 그 답을, 일이 되면 무엇을 맡겼는지 말한다.
    public static func hand(
        _ text: String, in root: URL = .plop, by errand: () throws(Errand.Trouble) -> Errand = { () throws(Errand.Trouble) in try Errand() }
    ) async -> String {
        switch await send(Parcel(.line, note: text), root, errand) {
        case .failure(let why): return why.line
        case .success(.waiting): return waiting
        case .success(.sent(.kept)): return say("맡겼어요.")
        case .success(.sent(.sent(let sent))):
            if let title = sent.parts.first?.title { return say("맡겼어요. \(title).") }
            guard let reply = sent.reply, let hand = try? errand() else { return say("맡겼어요.") }
            return await answer(reply, hand) ?? say("맡겼어요. 답은 앱에서 볼 수 있어요.")
        }
    }

    /// 묻지 않고 메모에 담는다.
    public static func keep(
        _ text: String, in root: URL = .plop, by errand: () throws(Errand.Trouble) -> Errand = { () throws(Errand.Trouble) in try Errand() }
    ) async -> String {
        switch await send(Parcel(.memo, text: text), root, errand) {
        case .failure(let why): why.line
        case .success(.waiting): waiting
        case .success(.sent): say("메모에 담았어요.")
        }
    }

    /// 내 차례가 몇 개이고 무엇인지.
    public static func turns(
        in root: URL = .plop, by errand: () throws(Errand.Trouble) -> Errand = { () throws(Errand.Trouble) in try Errand() }
    ) async -> String {
        let kept = await Kept.fresh(in: root, by: errand)
        if kept.trouble == .alone { return Delivery.Trouble.alone.line }
        let asks = kept.glance.asks
        let head = kept.trouble == .away ? say("컴퓨터에 닿지 않아 조금 전 것을 말할게요.") + " " : ""
        guard let first = asks.first else { return head + say("지금은 내 차례가 없어요.") }
        if asks.count == 1 { return head + say("하나 있어요. \(first.title), \(first.text)") }
        let names = asks.prefix(3).map(\.text).joined(separator: " ")
        return head + (asks.count > 3 ? say("\(asks.count)개 있어요. 먼저 셋만 말할게요. \(names)") : say("\(asks.count)개 있어요. \(names)"))
    }

    private static var waiting: String { say("지금은 컴퓨터에 닿지 않아요. 적어 두었다가 이어지면 보낼게요.") }

    private static func send(_ parcel: Parcel, _ root: URL, _ errand: () throws(Errand.Trouble) -> Errand) async -> Result<Delivery.End, Delivery.Trouble> {
        do throws(Delivery.Trouble) { return .success(try await Delivery.send(parcel, in: root, by: errand)) } catch { return .failure(error) }
    }

    /// 답이 다 올 때까지 조금 기다린다. Siri 는 오래 기다려 주지 않는다.
    private static func answer(_ id: Int, _ hand: Errand) async -> String? {
        for _ in 0..<4 {
            try? await Task.sleep(for: .seconds(2))
            guard let world = try? await within(.seconds(5), { try await hand.world() }) else { return nil }
            guard let talk = world.talk.first(where: { $0.id == id }), talk.isDone else { continue }
            if let place = talk.place { return say("‘\(place.title)’ 스레드에서 하고 있어요.") }
            return brief(talk.text)
        }
        return nil
    }

    /// 읽어 줄 만큼만. 문장 가운데서 끊지 않는다.
    static func brief(_ text: String) -> String {
        let plain = text.replacing(/[*_`#>]+/, with: "").split(whereSeparator: \.isWhitespace).joined(separator: " ")
        guard plain.count > 280 else { return plain }
        let head = String(plain.prefix(280))
        let end = head.lastIndex { ".?!".contains($0) }
        return (end.map { String(head[...$0]) } ?? head) + " " + say("나머지는 앱에서 볼 수 있어요.")
    }
}
