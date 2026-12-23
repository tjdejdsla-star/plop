import Foundation
import WebKit

/// 화면 파일을 앱 안에서 바로 건넨다. 서버의 /welcome/ 과 주소 모양이 같다(server/firstrun.py 의 SCREEN).
final class Page: NSObject, WKURLSchemeHandler {
    static let scheme = "plop-setup"
    static let start = URL(string: scheme + "://plop/welcome/")!
    private static let kinds = ["html": "text/html; charset=utf-8", "css": "text/css; charset=utf-8", "js": "text/javascript; charset=utf-8", "woff2": "font/woff2", "wav": "audio/wav"]
    private let web = Bundle.main.resourceURL!.appendingPathComponent("app/web", isDirectory: true)

    func webView(_ view: WKWebView, start task: WKURLSchemeTask) {
        guard let url = task.request.url, let file = file(url.path), let data = try? Data(contentsOf: file),
              let answer = HTTPURLResponse(url: url, statusCode: 200, httpVersion: "HTTP/1.1", headerFields: [
                  "Content-Type": Self.kinds[file.pathExtension] ?? "application/octet-stream", "Content-Length": String(data.count), "Cache-Control": "no-store"])
        else { return task.didFailWithError(URLError(.fileDoesNotExist)) }
        task.didReceive(answer)
        task.didReceive(data)
        task.didFinish()
    }

    func webView(_ view: WKWebView, stop task: WKURLSchemeTask) {}

    private func file(_ path: String) -> URL? {
        let at = path.split(separator: "/").map(String.init)
        guard !at.contains(".."), let top = at.first else { return nil }
        switch (top, at.count) {
        case ("welcome", 1): return web.appendingPathComponent("welcome/index.html")
        case ("welcome", 2): return web.appendingPathComponent(at[1] == "live.js" ? "desktop/live.js" : "welcome/" + at[1])
        case ("fonts", 2), ("sounds", 2): return web.appendingPathComponent(top + "/" + at[1])
        default: return nil
        }
    }
}

/// 이 Mac 에 깔린 plop
struct Installed {
    let version: String
    let port: Int

    static func find() -> Installed? {
        let plist = NSHomeDirectory() + "/Library/LaunchAgents/app.plop.server.plist"
        guard let job = NSDictionary(contentsOfFile: plist) as? [String: Any] else { return nil }
        let env = job["EnvironmentVariables"] as? [String: String] ?? [:]
        func value(_ name: String) -> String? { env["PLOP_" + name] ?? env.first { $0.key.hasSuffix("_" + name) }?.value }   // 먼저 깔린 plop 은 앞말이 다르다(server/oldnames.py)
        let data = value("DATA") ?? NSHomeDirectory() + "/Library/Application Support/plop/data"
        let port = (try? String(contentsOfFile: data + "/port", encoding: .utf8)) ?? value("SERVER_PORT") ?? value("PORT") ?? ""
        return Installed(version: version(job["WorkingDirectory"] as? String ?? ""), port: Int(port.trimmingCharacters(in: .whitespacesAndNewlines)) ?? 8787)
    }

    /// 이 앱이 품고 있는 판
    static let mine = version(Bundle.main.resourceURL!.appendingPathComponent("app").path)

    /// 새 판에서 달라진 것 몇 줄(release.json 의 news)
    static func news(_ ko: Bool) -> [String] {
        let news = release(Bundle.main.resourceURL!.appendingPathComponent("app").path)["news"] as? [String: [String]]
        return news?[ko ? "ko" : "en"] ?? []
    }

    /// 미리 보기 판(1.18.0-preview.2)은 같은 번호의 정식 판보다 앞이다
    static func newer(_ a: String, than b: String) -> Bool {
        func parts(_ v: String) -> [Int] {
            let half = v.split(separator: "-", maxSplits: 1).map { $0.split(separator: ".").compactMap { Int($0) } }
            let main = (half.first ?? []) + [0, 0, 0]
            return main.prefix(3) + [half.count > 1 ? half[1].first ?? 0 : .max]
        }
        return parts(b).lexicographicallyPrecedes(parts(a))
    }

    private static func release(_ app: String) -> [String: Any] {
        (try? JSONSerialization.jsonObject(with: Data(contentsOf: URL(fileURLWithPath: app + "/release.json")))) as? [String: Any] ?? [:]
    }

    static func version(_ app: String) -> String {
        if let v = release(app)["version"] as? String { return v }
        let code = (try? String(contentsOfFile: app + "/server.py", encoding: .utf8)) ?? ""
        guard let at = code.range(of: "(?m)^VERSION = \"[^\"]+\"", options: .regularExpression) else { return "0" }
        return String(code[at].split(separator: "\"")[1])
    }
}

/// 이 Mac 의 plop 서버에 묻는다. 앱의 화면은 서버와 주소가 달라 바로 물을 수 없다
enum Server {
    private static let session: URLSession = {
        let c = URLSessionConfiguration.ephemeral
        c.connectionProxyDictionary = [:]   // 회사 프록시를 거치지 않고 이 Mac 안에서만
        return URLSession(configuration: c)
    }()

    static var address: String { "http://127.0.0.1:\(Installed.find()?.port ?? 8787)" }

    static func call(_ path: String, _ body: String? = nil, within seconds: Double = 20) async -> (status: Int, text: String) {
        let here = address
        guard path.hasPrefix("/"), let url = URL(string: here + path) else { return (0, "") }
        var ask = URLRequest(url: url, cachePolicy: .reloadIgnoringLocalCacheData, timeoutInterval: seconds)
        if let body {
            ask.httpMethod = "POST"
            ask.httpBody = Data(body.utf8)
            for (name, value) in ["Content-Type": "application/json", "Origin": here, "X-Plop-Settings": "direct"] { ask.setValue(value, forHTTPHeaderField: name) }
        }
        guard let (data, answer) = try? await session.data(for: ask) else { return (0, "") }
        return ((answer as? HTTPURLResponse)?.statusCode ?? 0, String(decoding: data, as: UTF8.self))
    }
}
