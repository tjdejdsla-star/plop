import CoreGraphics
import Foundation

/// 그 Mac 에 떠서 사람의 답을 기다리는 시스템의 허용 창. 창 안의 글은 Mac 도 읽지 않아, 무엇을 묻는지는 창의 종류로만 안다.
public struct MacAsk: Readable, Hashable, Identifiable {
    public enum Kind: String, Sendable {
        /// 앱이 권한을 묻는다, 처음 여는 앱을 확인한다, 앱이 Mac 을 다루게 할지 묻는다
        case permission, app, control
        /// Mac 암호, Touch ID. Mac 앞의 사람에게 묻는 것이라 폰에서 답하게 하지 않는다
        case password, touch
    }

    public var id: Int
    public var kind: Kind
    /// 화면 모두에서 차지하는 자리(0~1)
    public var place: CGRect

    /// 폰의 화면 보기에서 누를 수 있나.
    public var canAnswerAfar: Bool { kind != .password && kind != .touch }

    public init(id: Int, kind: Kind, place: CGRect) { (self.id, self.kind, self.place) = (id, kind, place) }

    public init?(_ json: JSON) {
        guard let id = json["id"].int, let x = json["x"].double, let y = json["y"].double, let width = json["w"].double, let height = json["h"].double else { return nil }
        self.init(id: id, kind: json["kind"].text.flatMap(Kind.init) ?? .permission, place: CGRect(x: x, y: y, width: width, height: height))
    }
}
