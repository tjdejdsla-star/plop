import Foundation

/// 본체에 보내는 요청 하나.
public struct Call: Sendable, Hashable, Codable {
    public enum Method: String, Sendable, Codable { case get = "GET", post = "POST", put = "PUT", delete = "DELETE" }

    public var method: Method
    /// `/` 로 시작하는 주소. 물음표 뒤의 값까지 이미 다듬어 둔 것.
    public var path: String
    public var body: Data?
    public var headers: [String: String]
    /// 답을 기다리는 시간(초).
    public var patience: TimeInterval

    public init(_ method: Method = .get, _ path: String, body: Data? = nil, headers: [String: String] = [:], patience: TimeInterval = 20) {
        self.method = method
        self.path = path
        self.body = body
        self.headers = headers
        self.patience = patience
    }

    /// 화면의 언어. 본체는 답 속의 말을 여기에 맞춘다.
    public static let language = Bundle.module.preferredLocalizations.first ?? "ko"

    /// 길에 실어 보낼 머리말. 이름은 모두 소문자이고, 화면의 언어를 함께 알린다.
    public var sent: [String: String] {
        var all = Dictionary(headers.map { ($0.lowercased(), $1) }) { $1 }
        all["x-plop-lang"] = Self.language
        return all
    }
}

/// 본체의 답.
public struct Reply: Sendable {
    public var status: Int
    /// 머리말. 이름은 모두 소문자.
    public var headers: [String: String]
    public var body: Data

    public init(status: Int, headers: [String: String] = [:], body: Data = Data()) {
        self.status = status
        self.headers = headers
        self.body = body
    }
}

/// 조금씩 오는 답. 머리말이 먼저 오고 몸은 `chunks` 로 흘러온다. 읽기를 그만두면 요청도 거둔다.
public struct Flow: Sendable {
    public var status: Int
    public var headers: [String: String]
    public var chunks: AsyncThrowingStream<Data, any Error>

    public init(status: Int, headers: [String: String], chunks: AsyncThrowingStream<Data, any Error>) {
        self.status = status
        self.headers = headers
        self.chunks = chunks
    }
}

/// 본체에 닿는 길. 같은 Mac 안(LocalTransport), 폰에서 잠긴 연결(PlopLink), 시험용 가짜가 이것을 따른다.
public protocol Transport: Sendable {
    /// 답을 다 받아 돌려준다. 그만두면(Task 취소) 요청도 거둔다.
    func send(_ call: Call) async throws -> Reply
    /// 머리말을 받는 대로 돌려주고 몸은 흘려보낸다(바뀐 것 소식, 큰 파일).
    func open(_ call: Call) async throws -> Flow
    /// 화면이 보이기 시작했다. 줄을 늘 이어 두는 길(폰)만 귀담아듣는다.
    func wake() async
    /// 화면이 가려졌다. 하던 것을 마치고 줄을 놓는다.
    func sleep() async
}

public extension Transport {
    func wake() async {}
    func sleep() async {}
}

/// 왜 안 됐는지. 화면은 이것으로 할 말을 고른다.
public enum Fault: Error, Sendable, Hashable {
    /// 본체가 꺼져 있거나 닿지 않는다.
    case away
    /// 폰이 이어져 있지 않다(짝을 끊었거나 표가 지났다).
    case unpaired
    /// 기다려도 답이 없다.
    case slow
    /// 본체가 안 된다고 했다. 글은 그대로 보여도 되는 우리말이다.
    case refused(status: Int, say: String)
    /// 답을 알아볼 수 없다.
    case garbled
}
