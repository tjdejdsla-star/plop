import Foundation
import PlopData
import PlopStore
import ServiceManagement

extension Keeper.Hands {
    /// macOS 의 로그인 항목과 launchd. 이름표와 자리는 `tools/embed-core.sh` 가 앱 안에 넣는 것과 같다.
    static func mac(_ app: Bundle = .main, folder: URL) -> Self {
        let name = "\(app.bundleIdentifier ?? "plop").core"
        let agent = SMAppService.agent(plistName: "\(name).plist")
        let door = LocalTransport(folder: folder)
        return Self(
            isSettled: isSettled(app.bundleURL),
            mark: { mark(of: app.bundleURL.appending(path: "Contents/Helpers/plop-core")) },
            listing: {
                switch agent.status {
                case .enabled: .on
                case .requiresApproval: .needsConsent
                // 한 번도 올리지 않은 것은 notFound 로도 온다
                case .notRegistered, .notFound: .off
                @unknown default: .off
                }
            },
            list: { try agent.register() },
            kick: { await Program.run("/bin/launchctl", ["kickstart", "-k", "gui/\(getuid())/\(name)"]).isGood },
            isAnswering: { (try? await door.send(API.health))?.status == 200 },
            openSettings: { SMAppService.openSystemSettingsLoginItems() }
        )
    }

    /// 디스크 이미지나, 받은 자리에서 바로 열어 macOS 가 감춰 둔 자리(AppTranslocation)는 다음에 켤 때 없다.
    private static func isSettled(_ app: URL) -> Bool {
        let path = app.path(percentEncoded: false)
        return !path.hasPrefix("/Volumes/") && !path.contains("/AppTranslocation/")
    }

    private static func mark(of file: URL) -> String? {
        guard let facts = try? file.resourceValues(forKeys: [.contentModificationDateKey, .fileSizeKey]), let at = facts.contentModificationDate else { return nil }
        return "\(Int(at.timeIntervalSince1970)).\(facts.fileSize ?? 0)"
    }
}

/// 시스템의 작은 명령 하나를 돌린다.
nonisolated enum Program {
    struct End: Sendable {
        var code: Int32
        var said: String
        var isGood: Bool { code == 0 }
    }

    @concurrent static func run(_ path: String, _ words: [String]) async -> End {
        let task = Process(), pipe = Pipe()
        task.executableURL = URL(filePath: path)
        task.arguments = words
        task.standardOutput = pipe
        task.standardError = pipe
        do { try task.run() } catch { return End(code: -1, said: error.localizedDescription) }
        // 말이 많으면 관이 차서 멎는다. 먼저 다 읽고 기다린다
        let said = (try? pipe.fileHandleForReading.readToEnd()) ?? Data()
        task.waitUntilExit()
        return End(code: task.terminationStatus, said: String(decoding: said, as: UTF8.self))
    }
}
