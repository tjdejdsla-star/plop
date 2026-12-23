import Foundation
import PlopData
import PlopLink

/// 앱이 떠 있지 않을 때(위젯, 알림, 공유 메뉴, 단축어) 본체에 잠깐 다녀오는 손. 물을 때만 잇고, 쓰고 나면 줄은 스스로 놓인다.
///
///     let errand = try Errand()                  // 보고 있는 컴퓨터. 없으면 까닭(`Errand.Trouble`)을 던진다
///     let world = try await errand.world()       // 지금의 모든 것
///     try await errand.wire.tell(API.answer(…))  // 시키기
public nonisolated struct Errand: Sendable {
    public enum Trouble: Error, Sendable, Hashable {
        /// 이어 둔 컴퓨터가 없다.
        case alone
        /// 폰을 켜고 아직 잠금을 풀지 않아 열쇠를 읽을 수 없다.
        case locked
    }

    public let computer: Computer
    public let wire: Wire
    public let tray: Tray
    private let folder: URL?

    /// `id` 가 없으면 앱에서 보고 있는 컴퓨터로 간다.
    public init(to id: String? = nil, in root: URL = .plop, vault: any Vault = Keychain()) throws(Trouble) {
        let known: [PlopLink.Computer]
        do { known = try vault.all() } catch { throw .locked }
        let wanted = id ?? Computers.Kept.read(in: root)?.chosen
        guard let found = known.first(where: { $0.id == wanted }) ?? (id == nil ? known.first : nil) else { throw .alone }
        // 이름을 비워 두면 컴퓨터는 앱이 알려 준 이름을 그대로 둔다
        let app = Bundle.main.object(forInfoDictionaryKey: "CFBundleShortVersionString") as? String ?? ""
        let line = LinkTransport(found, as: Phone(name: "", app: app), vault: vault)
        self.init(Computer(id: found.id, name: found.name), over: line, keeping: Computers.place(found.id, in: root))
    }

    /// 다른 길로 다녀오기(시험, 갤러리).
    public init(_ computer: Computer, over transport: any Transport, keeping folder: URL? = nil) {
        (self.computer, self.folder) = (computer, folder)
        wire = Wire(transport)
        tray = Tray(in: folder)
    }

    /// 앱이 보고 있는 컴퓨터인가. 여러 대를 이어 두면 위젯은 보고 있는 것만 보인다.
    public static func isShown(_ id: String, in root: URL = .plop) -> Bool {
        let kept = Computers.Kept.read(in: root)
        return (kept?.chosen ?? kept?.all.first?.id) == id
    }

    /// 지금의 모든 것을 새로 묻는다.
    public func world() async throws(Fault) -> World { Raw(try await wire.ask(API.state).fields).world }

    /// 앱이 마지막으로 본 것.
    public var seen: World { folder.map(Plop.last) ?? World() }

    /// 그림의 몸.
    public func data(_ media: Media) async throws -> Data {
        let reply = try await wire.transport.send(API.media(media))
        guard reply.status == 200 else { throw Fault.refused(status: reply.status, say: "") }
        return reply.body
    }
}
