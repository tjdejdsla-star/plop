import AppKit
import CryptoKit
import PlopData
import PlopScreens
import PlopStore
import Security

extension Updater.Hands {
    /// GitHub 에 올린 dmg 를 받아 이 앱의 자리에 놓는다. `folder` 에 받은 것과 앞 판을 둔다.
    static func mac(_ app: Bundle = .main, folder: URL, core: any Transport) -> Self {
        let here = app.bundleURL
        let seal = Seal(of: here)
        let shelf = Shelter(app: here, folder: folder)
        let home = app.object(forInfoDictionaryKey: "PlopRepository") as? String ?? ""
        return Self(
            canSwap: seal?.team != nil && home.contains("/"),
            posted: {
                guard let url = URL(string: "https://api.github.com/repos/\(home)/releases?per_page=30") else { throw URLError(.badURL) }
                var ask = URLRequest(url: url, cachePolicy: .reloadIgnoringLocalCacheData, timeoutInterval: 20)
                ask.setValue("application/vnd.github+json", forHTTPHeaderField: "accept")
                let (data, answer) = try await URLSession.shared.data(for: ask)
                guard (answer as? HTTPURLResponse)?.statusCode == 200, let json = JSON(reading: data) else { throw URLError(.badServerResponse) }
                return json
            },
            fetch: { release, told in try await shelf.fetch(release, told) },
            unpack: { file, version in try await shelf.unpack(file, version, like: seal) },
            backup: { _ = try? await core.send(API.backup(why: "update")) },
            swap: { try shelf.swap(in: $0) },
            last: { shelf.last },
            reopen: { shelf.reopen() }
        )
    }
}

/// 앱의 서명. 새 판이 같은 이의 것인지 견준다.
nonisolated struct Seal: Sendable, Equatable {
    let id: String
    let team: String?

    init?(of app: URL) {
        var code: SecStaticCode?
        var facts: CFDictionary?
        guard SecStaticCodeCreateWithPath(app as CFURL, [], &code) == errSecSuccess, let code,
            SecCodeCopySigningInformation(code, SecCSFlags(rawValue: kSecCSSigningInformation), &facts) == errSecSuccess,
            let facts = facts as? [String: Any], let id = facts[kSecCodeInfoIdentifier as String] as? String
        else { return nil }
        self.id = id
        team = facts[kSecCodeInfoTeamIdentifier as String] as? String
    }

    /// 안의 파일이 하나라도 바뀌었거나, 이름표나 서명한 이가 다르면 거짓.
    func isOn(_ app: URL) -> Bool {
        guard let team, Seal(of: app) == self else { return false }
        var code: SecStaticCode?, rule: SecRequirement?
        let words = "anchor apple generic and identifier \"\(id)\" and certificate leaf[subject.OU] = \"\(team)\""
        guard SecStaticCodeCreateWithPath(app as CFURL, [], &code) == errSecSuccess, let code,
            SecRequirementCreateWithString(words as CFString, [], &rule) == errSecSuccess
        else { return false }
        let how = SecCSFlags(rawValue: kSecCSCheckAllArchitectures | kSecCSCheckNestedCode | kSecCSStrictValidate)
        return SecStaticCodeCheckValidity(code, how, rule) == errSecSuccess
    }
}

/// 받은 것과 앞 판을 두는 곳, 그리고 앱을 바꿔 놓는 손.
nonisolated struct Shelter: Sendable {
    let app: URL
    let folder: URL
    /// 이름 끝에 app 을 붙이지 않는다. 붙이면 macOS 가 앞 판도 plop 으로 알아 엉뚱한 것을 켤 수 있다.
    private var old: URL { folder.appending(path: "last/plop") }

    // MARK: 받기

    /// 표가 다르면 버린다.
    func fetch(_ release: Release, _ told: @escaping @MainActor (Double) -> Void) async throws -> URL {
        try FileManager.default.createDirectory(at: folder, withIntermediateDirectories: true)
        let file = folder.appending(path: "plop-\(release.version).dmg")
        if Self.digest(of: file) == release.digest { return file }
        let watch = Progress(told)
        let (made, answer) = try await URLSession.shared.download(from: release.url, delegate: watch)
        guard (answer as? HTTPURLResponse)?.statusCode == 200 else { throw URLError(.badServerResponse) }
        try? FileManager.default.removeItem(at: file)
        try FileManager.default.moveItem(at: made, to: file)
        guard Self.digest(of: file) == release.digest else {
            try? FileManager.default.removeItem(at: file)
            throw Updater.Trouble(say("받은 파일이 올린 것과 달라요. 잠시 뒤에 다시 받아 주세요."))
        }
        return file
    }

    static func digest(of file: URL) -> String? {
        guard let data = try? Data(contentsOf: file, options: .mappedIfSafe) else { return nil }
        return SHA256.hash(data: data).map { String(format: "%02x", $0) }.joined()
    }

    private final class Progress: NSObject, URLSessionTaskDelegate {
        private let told: @MainActor (Double) -> Void
        @MainActor private var ear: NSKeyValueObservation?

        init(_ told: @escaping @MainActor (Double) -> Void) { self.told = told }

        func urlSession(_ session: URLSession, didCreateTask task: URLSessionTask) {
            let told = told
            let ear = task.progress.observe(\.fractionCompleted) { progress, _ in
                let part = progress.fractionCompleted
                Task { @MainActor in told(part) }
            }
            Task { @MainActor in self.ear = ear }
        }
    }

    // MARK: 꺼내기

    /// dmg 를 화면에 띄우지 않고 열어 안의 앱을 옆에 옮겨 놓고 서명을 살핀다.
    func unpack(_ file: URL, _ version: Version, like seal: Seal?) async throws -> URL {
        let files = FileManager.default
        let spot = folder.appending(path: "open"), next = folder.appending(path: "next/plop.app")
        try? files.removeItem(at: next.deletingLastPathComponent())
        try files.createDirectory(at: spot, withIntermediateDirectories: true)
        try files.createDirectory(at: next.deletingLastPathComponent(), withIntermediateDirectories: true)
        let opened = await Program.run("/usr/bin/hdiutil", ["attach", "-nobrowse", "-readonly", "-noautoopen", "-mountpoint", spot.path(percentEncoded: false), file.path(percentEncoded: false)])
        guard opened.isGood else { throw Updater.Trouble(say("받은 파일을 열지 못했어요.")) }
        let inside = try? files.contentsOfDirectory(at: spot, includingPropertiesForKeys: nil).first { $0.pathExtension == "app" }
        let copied = if let inside { await Program.run("/usr/bin/ditto", [inside.path(percentEncoded: false), next.path(percentEncoded: false)]).isGood } else { false }
        _ = await Program.run("/usr/bin/hdiutil", ["detach", "-force", spot.path(percentEncoded: false)])
        guard copied, seal?.isOn(next) == true, Self.version(of: next) == version else {
            try? files.removeItem(at: next)
            throw Updater.Trouble(say("받은 앱의 서명이 지금 것과 달라서 바꾸지 않았어요."))
        }
        try? files.removeItem(at: file)
        return next
    }

    // MARK: 바꾸기

    var last: (version: Version, app: URL)? { Self.version(of: old).map { ($0, old) } }

    /// 지금 앱은 `last` 로 옮기고 새것을 그 자리에 놓는다. 놓지 못하면 도로 제자리에 둔다.
    func swap(in new: URL) throws {
        let files = FileManager.default
        let out = folder.appending(path: "out-\(UUID().uuidString)")
        try files.moveItem(at: app, to: out)
        do { try files.moveItem(at: new, to: app) } catch {
            try? files.moveItem(at: out, to: app)
            throw error
        }
        try? files.removeItem(at: old)
        try? files.createDirectory(at: old.deletingLastPathComponent(), withIntermediateDirectories: true)
        try? files.moveItem(at: out, to: old)
    }

    static func version(of app: URL) -> Version? {
        guard let data = try? Data(contentsOf: app.appending(path: "Contents/Info.plist")),
            let facts = try? PropertyListSerialization.propertyList(from: data, format: nil) as? [String: Any]
        else { return nil }
        return (facts["CFBundleShortVersionString"] as? String).map { Version($0) }
    }

    /// 이 앱이 꺼지기를 기다렸다가 같은 자리의 것을 뒤에서 켠다. 하던 화면을 가리지 않는다.
    @MainActor func reopen() {
        let task = Process()
        task.executableURL = URL(filePath: "/bin/sh")
        task.arguments = ["-c", "while kill -0 \"$1\" 2>/dev/null; do sleep 0.2; done; exec /usr/bin/open -g \"$2\"", "sh", "\(getpid())", app.path(percentEncoded: false)]
        guard (try? task.run()) != nil else { return }
        NSApp.terminate(nil)
    }
}
