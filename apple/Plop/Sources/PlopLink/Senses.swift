import Dispatch
import Foundation
import Network

/// 망이 바뀌는 것과 같은 Wi-Fi 의 컴퓨터를 알아보는 눈. 시험에서는 흉내로 바꾼다.
struct Senses: Sendable {
    /// 지금 망을 먼저 주고, 바뀔 때마다 준다
    var grounds: @Sendable () -> AsyncStream<Ground> = Ground.watch
    /// 그 방의 컴퓨터를 찾을 때마다 주소를 준다
    var spots: @Sendable (_ room: String) -> AsyncStream<Spot> = Finder.watch
}

/// 폰이 지금 어떤 망에 있나.
struct Ground: Sendable, Hashable {
    var online = true
    /// Wi-Fi 나 선에 이어져 있다
    var home = true
    /// VPN 이 켜져 있다. Tailscale 주소는 이때만 닿는다
    var tunnel = true
    /// 망이 바뀐 것을 알아보는 표(어느 문으로, 어느 공유기로)
    var mark = ""

    static func watch() -> AsyncStream<Ground> {
        AsyncStream(bufferingPolicy: .bufferingNewest(1)) { out in
            let monitor = NWPathMonitor()
            monitor.pathUpdateHandler = { out.yield(Ground($0)) }
            out.onTermination = { _ in monitor.cancel() }
            monitor.start(queue: DispatchQueue(label: "plop.link.ground", qos: .utility))
        }
    }

    init() {}

    init(_ path: NWPath) {
        online = path.status != .unsatisfied
        home = path.usesInterfaceType(.wifi) || path.usesInterfaceType(.wiredEthernet)
        tunnel = path.availableInterfaces.contains { $0.type == .other }
        mark = (path.availableInterfaces.map(\.name) + path.gateways.map { "\($0)" }).joined(separator: " ")
    }

    /// 이 망에서 두드려 볼 만한 주소인가. 남의 망에 있는 같은 번호를 부르지 않는다.
    func reaches(_ spot: Spot) -> Bool { spot.tailscale ? tunnel : home || spot.ip[0] == 127 }
}

/// 같은 Wi-Fi 에서 컴퓨터를 찾는다(_plop._tcp). 이름표의 r 은 방 이름의 앞 10글자다.
enum Finder {
    static func watch(_ room: String) -> AsyncStream<Spot> { watch(room, over: NWParameters()) }

    static func watch(_ room: String, over how: NWParameters) -> AsyncStream<Spot> {
        AsyncStream { out in
            let queue = DispatchQueue(label: "plop.link.finder", qos: .utility)
            let browser = NWBrowser(for: .bonjourWithTXTRecord(type: "_plop._tcp", domain: nil), using: how)
            browser.browseResultsChangedHandler = { _, changes in
                for change in changes {
                    let found: NWBrowser.Result
                    switch change {
                    case .added(let new), .changed(_, let new, _): found = new
                    default: continue
                    }
                    guard case .bonjour(let mark) = found.metadata, mark["r"] == String(room.prefix(10)) else { continue }
                    resolve(found.endpoint, over: how, on: queue) { out.yield($0) }
                }
            }
            out.onTermination = { _ in browser.cancel() }
            browser.start(queue: queue)
        }
    }

    /// 이름을 주소로 바꾼다. UDP 는 길만 정하고 아무것도 보내지 않아서 컴퓨터를 귀찮게 하지 않는다.
    private static func resolve(
        _ name: NWEndpoint, over base: NWParameters, on queue: DispatchQueue, found: @escaping @Sendable (Spot) -> Void
    ) {
        let how = NWParameters.udp
        how.requiredInterfaceType = base.requiredInterfaceType
        (how.defaultProtocolStack.internetProtocol as? NWProtocolIP.Options)?.version = .v4  // 컴퓨터의 문은 IPv4 뿐이다
        let probe = NWConnection(to: name, using: how)
        probe.stateUpdateHandler = { state in
            switch state {
            case .ready:
                if case .hostPort(.ipv4(let ip), let port) = probe.currentPath?.remoteEndpoint,
                    let spot = Spot(ip: [UInt8](ip.rawValue), port: port.rawValue)
                {
                    found(spot)
                }
                probe.cancel()
            case .waiting, .failed: probe.cancel()
            default: break
            }
        }
        probe.start(queue: queue)
    }
}
