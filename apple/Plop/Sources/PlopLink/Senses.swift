import Dispatch
import Foundation
import Network

/// 망이 바뀌는 것과 같은 Wi-Fi 의 컴퓨터를 알아보는 눈. 시험에서는 흉내로 바꾼다.
struct Senses: Sendable {
    /// 지금 망을 먼저 주고, 바뀔 때마다 준다
    var grounds: @Sendable () -> AsyncStream<Ground> = Ground.watch
    /// 그 방의 컴퓨터를 찾을 때마다 주소를 준다
    var spots: @Sendable (_ room: String) -> AsyncStream<Spot> = Finder.watch
    /// 지금 두드려 볼 만한 주소인가. 남의 망에 있는 같은 번호를 부르지 않는다
    var reaches: @Sendable (Spot) -> Bool = { spot in Door.all().contains { $0.leads(to: spot) } }
}

/// 폰이 지금 어떤 망에 있나.
struct Ground: Sendable, Hashable {
    var online = true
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
        mark = "\(path.availableInterfaces.map(\.name)) \(path.gateways) \(Door.all())"
    }
}

/// 이 기기가 망으로 나가는 문 하나와 거기서 쓰는 주소. NWPath 는 Tailscale 과 핫스팟을 보여 주지 않아 시스템에 바로 묻는다.
struct Door: Sendable, Hashable {
    let name: String
    let ip: [UInt8]

    /// en 은 Wi-Fi 와 선, bridge 는 핫스팟, utun 은 VPN 이다. 통신사도 Tailscale 과 같은 번호를 나눠 주어 이름까지 본다.
    func leads(to spot: Spot) -> Bool {
        if spot.tailscale { return name.hasPrefix("utun") && Spot(ip: ip, port: spot.port)?.tailscale == true }
        return name.hasPrefix("en") || name.hasPrefix("bridge") || ip == spot.ip
    }

    static func all() -> [Door] {
        var list: UnsafeMutablePointer<ifaddrs>?
        guard getifaddrs(&list) == 0, let list else { return [] }
        defer { freeifaddrs(list) }
        return sequence(first: list) { $0.pointee.ifa_next }.compactMap {
            guard let ip = $0.pointee.ifa_addr, ip.pointee.sa_family == AF_INET else { return nil }
            let number = ip.withMemoryRebound(to: sockaddr_in.self, capacity: 1) { $0.pointee.sin_addr }
            return Door(name: String(cString: $0.pointee.ifa_name), ip: withUnsafeBytes(of: number) { [UInt8]($0) })
        }
    }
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
