import Foundation

/// 앱에 든 스크립트를 돌리며 "@plop …" 줄을 읽는다(줄의 뜻은 tools/install/install.command 머리말).
@MainActor
final class Scripts {
    struct Outcome {
        var why: String?   // 멈춘 까닭 이름. 잘 끝났으면 없음
        var log = ""
    }

    private var process: Process?
    private var whenDone: (() -> Void)?
    var busy: Bool { process != nil }

    func run(_ name: String, from app: URL = Bundle.main.bundleURL, _ env: [String: String], step: @escaping (String) -> Void = { _ in }) async -> Outcome {
        guard process == nil else { return Outcome(why: "copy") }
        let task = Process(), pipe = Pipe()
        task.executableURL = URL(fileURLWithPath: "/bin/bash")
        task.arguments = [app.appendingPathComponent("Contents/Resources/" + name).path]
        task.environment = ProcessInfo.processInfo.environment.merging(env) { $1 }.merging(["PLOP_PROGRESS": "1"]) { $1 }
        task.standardInput = FileHandle.nullDevice
        task.standardOutput = pipe
        task.standardError = pipe

        let (lines, feed) = AsyncStream.makeStream(of: String.self)
        let cut = Lines()
        pipe.fileHandleForReading.readabilityHandler = { handle in
            let data = handle.availableData
            cut.add(data).forEach { feed.yield($0) }
            if data.isEmpty { handle.readabilityHandler = nil; feed.finish() }
        }
        task.terminationHandler = { _ in   // 뒤에 남은 프로그램이 출력을 쥐고 있어도 여기서 끝낸다
            DispatchQueue.global().asyncAfter(deadline: .now() + 1) { feed.finish() }
        }
        do { try task.run() } catch { return Outcome(why: "copy", log: error.localizedDescription) }
        process = task

        var why: String?, log: [String] = []
        for await line in lines {
            let word = line.split(separator: " ").map(String.init)
            if word.first == "@plop" {
                if word.count > 2, word[1] == "step" { step(word[2]) }
                if word.count > 2, word[1] == "fail" { why = word[2] }
            } else if !word.isEmpty {
                log.append(line.trimmingCharacters(in: .whitespaces))
            }
        }
        while task.isRunning { try? await Task.sleep(nanoseconds: 50_000_000) }
        process = nil
        whenDone?()
        return Outcome(why: task.terminationStatus == 0 ? nil : why ?? "copy", log: log.suffix(30).joined(separator: "\n"))
    }

    /// 돌던 것을 그만두게 하고, 정말 끝나면 알린다. 설치 스크립트는 하던 것을 되돌려 놓고 끝난다
    func stop(_ done: @escaping () -> Void) {
        whenDone = done
        process?.terminate()
    }
}

/// 들어오는 대로 모아 줄마다 끊는다. 읽는 쪽은 늘 한 자리(readabilityHandler)뿐이다
private final class Lines: @unchecked Sendable {
    private var rest = Data()

    func add(_ data: Data) -> [String] {
        rest.append(data)
        var out: [String] = []
        while let end = rest.firstIndex(of: 10) {
            out.append(String(decoding: rest[rest.startIndex..<end], as: UTF8.self))
            rest = Data(rest[rest.index(after: end)...])
        }
        if data.isEmpty, !rest.isEmpty { out.append(String(decoding: rest, as: UTF8.self)); rest = Data() }
        return out
    }
}
