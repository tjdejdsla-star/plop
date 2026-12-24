import Foundation
import PlopData
import PlopStore

/// 앱 밖에서 맡은 것을 보낸다. 닿지 않으면 적어 두고, 앱이 이어질 때 보낸다.
public nonisolated enum Delivery {
    public enum End: Sendable, Equatable {
        case sent(Parcel.End)
        /// 적어 두었다.
        case waiting
    }

    public enum Trouble: Error, Sendable, Equatable {
        case alone
        /// 본체가 안 된다고 했거나 적어 두지도 못했다.
        case failed(String)

        public var line: String {
            switch self {
            case .alone: say("plop 과 연결이 풀렸어요. 앱에서 내 Mac 을 다시 연결해 주세요")
            case .failed(let why): why
            }
        }
    }

    public static func send(
        _ parcel: Parcel, in root: URL = .plop, by errand: () throws(Errand.Trouble) -> Errand = { () throws(Errand.Trouble) in try Errand() }
    ) async throws(Trouble) -> End {
        let hand: Errand
        do throws(Errand.Trouble) { hand = try errand() } catch {
            throw error == .alone ? .alone : .failed(say("잠금을 풀고 다시 해 주세요"))
        }
        do {
            // 파일이 있으면 휴대전화 망에서 오래 걸린다
            return .sent(try await within(.seconds(parcel.files.isEmpty ? 15 : 280)) { try await parcel.send(over: hand.wire) })
        } catch {
            if case .refused(let status, _) = error as? Fault, status < 500 { throw .failed((error as? Fault ?? .away).line) }
            // 늦게 닿았을 수도 있다. 같은 표로 다시 보내므로 두 번 맡겨지지 않는다
            do { try hand.tray.put(parcel) } catch { throw .failed(say("폰에 적어 두지 못했어요. 자리가 모자란지 봐 주세요")) }
            return .waiting
        }
    }
}
