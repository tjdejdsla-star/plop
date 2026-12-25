#if DEBUG
import Foundation
import PlopData
import PlopLink
import PlopStore

/// 시험하고 찍을 때의 실행 인자. 시험판(Debug)은 이것 없이는 어떤 본체에도 붙지 않는다.
///
///     -port 8901          연습용 본체(tools/demo.sh)에 붙는다. 없으면 지어낸 자료(Plop.sample)
///     -empty YES          아무것도 없는 첫날
///     -go thread/3        이 화면으로 연다(`Place` 의 주소)
///     -go show/image/done/18/show/0   결과물 하나를 크게(갈래/본체의 자리). 바깥에서는 열 수 없고 찍을 때만 쓴다
///     -link YES           배포판처럼 짝지은 컴퓨터에 잇는다. 열쇠고리를 쓰므로 서명해서 지은 것이어야 한다(tools/pair.sh)
///     -ticket plop://pair#…   이 표를 QR 로 읽은 것처럼 연다. -join YES 면 묻지 않고 잇는다
///     -family plop://pair#…   이 표가 내 Apple 계정의 자리에 놓여 있는 것처럼 한다. 빈칸으로 여러 개
///     -quietly YES        알림을 묻지 않고 조용히 받는다. 시뮬레이터에서 허용 창 없이 알림을 볼 때
///     -cut YES            켜자마자 이어 둔 컴퓨터를 모두 끊는다(시뮬레이터의 열쇠고리를 비울 때)
///     -keep YES           앱처럼 마지막에 본 것을 남긴다. 본체를 끈 채 다시 켜 볼 때 쓴다. 없으면 늘 처음과 같다
///     -more YES           서랍과 설정의 "더 보기"를 펼친 채로
///     -pick auto|super    권한에서 그 단계를 고른 것처럼. 켤지 묻는 데까지만 간다
///     -news YES           켠 뒤에 한 번 하는 말(새 판에서 달라진 것)을 하게
///     -typing YES         첫 화면을 글을 쓰는 모습으로
///     -drop tell|think|work   첫 화면의 물방울이 마지막 답을 바로 내쉰다 | 고민한다 | 일한다
///     -far YES            폰의 Mac 화면을 잇지 않고, 이어진 모습으로(찍을 때)
///     -opening play|1.4   앱을 켤 때의 장면을 보인다. 숫자면 그 초에 멈춘 채로
///     -start hello|scan|fail|first|notice|tour|missing   첫 실행의 그 장면(찍을 때)
public nonisolated struct Trial: Sendable {
    public static var place: Place? { UserDefaults.standard.string(forKey: "go").flatMap { Place($0) } }
    public static var links: Bool { UserDefaults.standard.bool(forKey: "link") }
    public static var ticket: String? { UserDefaults.standard.string(forKey: "ticket") }
    public static var family: (any Kindred)? { UserDefaults.standard.string(forKey: "family").map(Laid.init) }
    public static var joins: Bool { UserDefaults.standard.bool(forKey: "join") }
    public static var cuts: Bool { UserDefaults.standard.bool(forKey: "cut") }
    public static var isQuiet: Bool { UserDefaults.standard.bool(forKey: "quietly") }
    static var isTyping: Bool { UserDefaults.standard.bool(forKey: "typing") }
    static var drop: String? { UserDefaults.standard.string(forKey: "drop") }
    static var tellsNews: Bool { UserDefaults.standard.bool(forKey: "news") }
    static var showsFar: Bool { UserDefaults.standard.bool(forKey: "far") }
    /// Mac 허용 창 카드가 연습용 화면에 바로 들어갈 암호(`-macpass 1`).
    static var macPassword: String? { UserDefaults.standard.string(forKey: "macpass") }
    static var showsMore: Bool { UserDefaults.standard.bool(forKey: "more") }
    static var asked: Level? { UserDefaults.standard.string(forKey: "pick").flatMap(Level.init) }
    public static var opening: String? { UserDefaults.standard.string(forKey: "opening") }
    public static var start: String? { UserDefaults.standard.string(forKey: "start") }

    private struct Laid: Kindred {
        let text: String
        func tickets() -> [Ticket] { text.split(separator: " ").compactMap { try? Ticket(String($0)) } }
    }

    static func show(_ path: String) -> Show? {
        let parts = path.split(separator: "/", maxSplits: 1).map(String.init)
        guard parts.count == 2, let kind = Show.Kind(rawValue: parts[0]), let media = Media("/" + parts[1]) else { return nil }
        return Show(kind, media)
    }

    @MainActor public static func computers() -> Computers {
        let port = UserDefaults.standard.integer(forKey: "port")
        let isEmpty = UserDefaults.standard.bool(forKey: "empty")
        let folder = UserDefaults.standard.bool(forKey: "keep") ? URL.cachesDirectory.appending(path: "trial") : nil
        let computers = Computers(keeping: folder) { _ -> (any Transport)? in
            if port > 0 { return LocalTransport(port: port) }
            return isEmpty ? FakeTransport() : Plop.sampleTransport
        }
        computers.add(Computer(id: Computer.hereID, name: "연습용"))
        return computers
    }
}
#endif
