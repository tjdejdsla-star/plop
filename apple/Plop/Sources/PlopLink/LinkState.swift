import Foundation
import Network
import PlopData
import Security

/// 컴퓨터와 이어진 모습. 화면은 이것만 보면 된다.
public enum LinkState: Sendable, Hashable {
    /// 앱이 쉬는 동안. 요청이 오면 그때만 잠깐 잇는다
    case resting
    case connecting
    case connected(Way)
    /// 잇지 못했다. 저절로 풀릴 수 있는 까닭이면 뒤에서 계속 다시 해 본다
    case apart(Trouble)
}

/// 컴퓨터에 닿은 길.
public enum Way: Sendable, Hashable {
    /// 같은 Wi-Fi 에서 바로
    case wifi
    /// Tailscale 주소로 바로
    case tailscale
    /// 중계를 거쳐서
    case relay

    var direct: Bool { self != .relay }
}

/// 잇지 못한 까닭.
public enum Trouble: Error, Sendable, Hashable, CaseIterable {
    /// 컴퓨터가 꺼져 있거나 plop 이 돌지 않는다
    case computerOff
    /// 폰이 어떤 망에도 이어져 있지 않다
    case phoneOffline
    /// 중계 서버에 닿지 않는다
    case relayDown
    /// 컴퓨터가 이 폰을 지웠다
    case forgotten
    /// 짝 표가 지났거나 이미 썼다
    case expired
    /// 컴퓨터에 이을 수 있는 기기 수를 넘었다
    case full
    /// 답한 컴퓨터가 QR 의 그 컴퓨터가 아니다
    case stranger
    /// 폰의 시계가 맞지 않아 중계의 인증서를 믿을 수 없다
    case clock
    /// 앱과 컴퓨터의 plop 이 서로 모르는 판이다
    case version

    /// 사람이 무언가를 해야 풀린다. 혼자 다시 해 보지 않는다.
    var final: Bool {
        switch self {
        case .forgotten, .expired, .full, .version: true
        case .computerOff, .phoneOffline, .relayDown, .stranger, .clock: false
        }
    }

    /// 요청한 쪽에 돌려줄 까닭.
    var fault: Fault {
        switch self {
        case .forgotten, .expired, .full: .unpaired
        default: .away
        }
    }

    /// 화면에 그대로 보여도 되는 말.
    public var say: String {
        switch self {
        case .computerOff: String(localized: "컴퓨터에 닿지 않아요. 켜져 있고 plop 이 돌고 있는지 봐 주세요.")
        case .phoneOffline: String(localized: "폰이 인터넷에 이어져 있지 않아요.")
        case .relayDown: String(localized: "중계 서버에 닿지 않아요. 같은 Wi-Fi 에서는 바로 이어져요.")
        case .forgotten: String(localized: "컴퓨터에서 이 폰의 연결을 끊었어요. QR 로 다시 이어 주세요.")
        case .expired: String(localized: "QR 이 지났거나 이미 쓴 것이에요. 컴퓨터에서 새 QR 을 열어 주세요.")
        case .full: String(localized: "이을 수 있는 기기 수가 꽉 찼어요. 컴퓨터의 설정에서 안 쓰는 기기를 끊어 주세요.")
        case .stranger: String(localized: "QR 에 적힌 컴퓨터가 아니에요. 컴퓨터에서 새 QR 을 열어 주세요.")
        case .clock: String(localized: "폰의 날짜와 시각이 맞지 않아 이을 수 없어요. 설정에서 시각을 자동으로 맞춰 주세요.")
        case .version: String(localized: "앱과 컴퓨터의 plop 판이 서로 맞지 않아요. 둘 다 업데이트해 주세요.")
        }
    }
}

/// 줄 하나가 끝난 까닭.
enum End: Error, Sendable, Hashable {
    /// 말없이 끊겼거나 물어도 답이 없다
    case gone
    /// 정한 시간 안에 열리지 않았다
    case late
    /// 저쪽이 닫았다. 번호는 중계가 정한 것(link/docs/PROTOCOL.md 5장)
    case closed(UInt16)
    /// 이 폰이 닫았다
    case ours
    /// 풀리지 않는 글이 왔다. 고쳤거나, 되풀이했거나, 차례가 바뀐 것이다
    case broken
    case forgotten
    /// 인사를 받아 주지 않았다
    case refused(Trouble)
    case clock

    static let macOffline: UInt16 = 4004, macReconnected: UInt16 = 4002

    init(_ error: NWError) {
        // 폰의 시계가 틀리면 멀쩡한 인증서가 지났거나 아직 이른 것으로 보인다
        if case .tls(let code) = error, code == errSSLCertExpired || code == errSSLCertNotYetValid {
            self = .clock
        } else {
            self = .gone
        }
    }
}
