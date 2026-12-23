#if DEBUG
import Foundation
import PlopData
import PlopStore

/// 시험하고 찍을 때의 실행 인자. 시험판(Debug)은 이것 없이는 어떤 본체에도 붙지 않는다.
///
///     -port 8901          연습용 본체(tools/demo.sh)에 붙는다. 없으면 지어낸 자료(Plop.sample)
///     -empty YES          아무것도 없는 첫날
///     -go thread/3        이 화면으로 연다(`Place` 의 주소)
public nonisolated struct Trial: Sendable {
    public static var place: Place? { UserDefaults.standard.string(forKey: "go").flatMap { Place($0) } }

    @MainActor public static func computers() -> Computers {
        let port = UserDefaults.standard.integer(forKey: "port")
        let isEmpty = UserDefaults.standard.bool(forKey: "empty")
        let computers = Computers(keeping: nil) { _ -> (any Transport)? in
            if port > 0 { return LocalTransport(port: port) }
            return isEmpty ? FakeTransport() : Plop.sampleTransport
        }
        computers.add(Computer(id: Computer.hereID, name: "연습용"))
        return computers
    }
}
#endif
