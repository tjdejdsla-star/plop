import Foundation

/// 폰에서 그 Mac 의 화면을 볼 수 있는 형편.
public struct ScreenState: Readable {
    /// macOS 의 화면 공유가 켜져 있나.
    public var isOn: Bool
    /// Mac 에 로그인하는 이름. 짝지은 폰에만 알려 준다.
    public var user: String
    /// 중계를 거쳐서도 열어 두었나.
    public var isFarOK: Bool
    /// 모니터들의 자리(점). 하나면 비어 있다.
    public var displays: [Display]
    /// 지금 보고 있는 폰들. Mac 의 표시가 쓴다.
    public var watching: [Watcher]

    public struct Display: Readable, Hashable {
        public var x: Double, y: Double, width: Double, height: Double

        public init(x: Double, y: Double, width: Double, height: Double) { (self.x, self.y, self.width, self.height) = (x, y, width, height) }

        public init?(_ json: JSON) {
            guard let x = json["x"].double, let y = json["y"].double, let width = json["w"].double, let height = json["h"].double, width > 0, height > 0 else { return nil }
            self.init(x: x, y: y, width: width, height: height)
        }
    }

    public struct Watcher: Readable, Hashable, Identifiable {
        public var id: String
        public var name: String
        public var since: Date?

        public init?(_ json: JSON) {
            guard let id = json["id"].text else { return nil }
            self.id = id
            name = json["name"].text ?? "iPhone"
            since = json["since"].date
        }
    }

    public init?(_ json: JSON) {
        isOn = json["on"].bool ?? false
        user = json["user"].text ?? ""
        isFarOK = json["relay"].bool ?? false
        displays = json["displays"].all()
        watching = json["watching"].all()
    }
}

/// 화면을 열 수 없는 까닭. 화면마다 할 말과 할 일이 다르다.
public enum ScreenNo: Error, Sendable, Hashable {
    case sharingOff, busy, tooOften, notAllowed, needsTailscale, notHere
    /// Mac 앞의 사람이 방금 끊었다.
    case stopped
    case fault(Fault)

    init(_ word: String?, code: String?) {
        self =
            switch code ?? word {
            case "sharing-off": .sharingOff
            case "busy": .busy
            case "too-many": .tooOften
            case "not-allowed": .notAllowed
            case "stopped": .stopped
            case "need-tailscale": .needsTailscale
            default: .fault(.garbled)
            }
    }
}

extension API {
    public static let screen = Query<ScreenState>(get("/macview/status"))
    /// 답이 `ok: false` 여도 까닭을 읽어야 해서 따로 푼다.
    public static let openScreen = Query<Result<String, ScreenNo>>(post("/macview/open")) { json in
        if let id = json["sid"].text { return .success(id) }
        return .failure(ScreenNo(json["error"].text, code: json["code"].text))
    }
    public static func watch(screen id: String) -> Call { get("/macview/stream", ["sid": id], patience: 15) }
    public static func type(screen id: String, turn: Int, _ data: Data) -> Call {
        post("/macview/send", ["sid": .string(id), "n": .int(turn), "d": .string(data.base64EncodedString())])
    }
    public static func close(screen id: String) -> Call { post("/macview/close", ["sid": .string(id)]) }
    /// Mac 이 복사해 둔 글.
    public static func copied(screen id: String) -> Query<String> { Query(get("/macview/copied", ["sid": id])) { $0["text"].text ?? "" } }
    /// Mac 의 클립보드에 글을 넣는다.
    public static func copy(screen id: String, _ text: String) -> Call { post("/macview/copy", ["sid": .string(id), "text": .string(text)]) }

    // MARK: 그 Mac 의 앱에서

    public static let screenHere = Query<ScreenState>(get("/internal/macview"))
    public static func watching(phone id: String, _ isOn: Bool) -> Call { post("/internal/macview/allow", ["id": .string(id), "on": .bool(isOn)]) }
    public static func farScreen(_ isOn: Bool) -> Call { post("/internal/macview/relay", ["on": .bool(isOn)]) }
    /// 보고 있는 폰을 모두 끊는다.
    public static let stopScreen = post("/internal/macview/stop")
    /// macOS 의 화면 공유 설정을 연다.
    public static let sharingPane = post("/internal/macview/settings")
    /// Mac 에 허용 창이 뜨면 폰에 알리나.
    public static let tellsMacAsks = Query<Bool>(get("/internal/macask")) { $0["on"].bool ?? true }
    public static func tellMacAsks(_ isOn: Bool) -> Call { post("/internal/macask", ["on": .bool(isOn)]) }
}
