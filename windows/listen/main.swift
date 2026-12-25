// plop-listen <녹음이나 영상 파일> [언어]
// 말을 이 Mac 안에서 글로 옮긴다. 인터넷으로 보내지 않는다. 한 줄에 "초<탭>말". core/src/listen.rs 가 부른다.
import AVFoundation
import Speech

struct Failure: LocalizedError {
    let errorDescription: String?
    init(_ why: String) { errorDescription = why }
}

/// 영상이면 소리만 임시 파일로 뽑는다.
@available(macOS 26.0, *)
func sound(of url: URL) async throws -> (url: URL, temporary: Bool) {
    let asset = AVURLAsset(url: url)
    guard try await !asset.loadTracks(withMediaType: .video).isEmpty else { return (url, false) }
    guard let pull = AVAssetExportSession(asset: asset, presetName: AVAssetExportPresetAppleM4A) else {
        throw Failure("소리를 꺼낼 수 없는 영상이에요.")
    }
    let out = FileManager.default.temporaryDirectory.appendingPathComponent(UUID().uuidString + ".m4a")
    try await pull.export(to: out, as: .m4a)
    return (out, true)
}

@available(macOS 26.0, *)
func listen(_ path: String, _ language: String) async throws {
    guard let locale = await SpeechTranscriber.supportedLocale(equivalentTo: Locale(identifier: language)) else {
        throw Failure("이 언어는 받아쓸 수 없어요: \(language)")
    }
    let words = SpeechTranscriber(locale: locale, transcriptionOptions: [], reportingOptions: [], attributeOptions: [.audioTimeRange])
    // 그 언어를 처음 쓰면 macOS 가 받아쓰기 자료를 한 번 내려받는다
    if let load = try await AssetInventory.assetInstallationRequest(supporting: [words]) { try await load.downloadAndInstall() }
    let analyzer = SpeechAnalyzer(modules: [words])
    let printing = Task {
        for try await part in words.results where part.isFinal {
            let text = String(part.text.characters).trimmingCharacters(in: .whitespacesAndNewlines)
            guard !text.isEmpty else { continue }
            print("\(Int(max(0, part.range.start.seconds)))\t\(text)")
            fflush(stdout)
        }
    }
    let source = try await sound(of: URL(fileURLWithPath: path))
    defer { if source.temporary { try? FileManager.default.removeItem(at: source.url) } }
    if let end = try await analyzer.analyzeSequence(from: AVAudioFile(forReading: source.url)) {
        try await analyzer.finalizeAndFinish(through: end)
    } else {
        await analyzer.cancelAndFinishNow()
    }
    try await printing.value
}

let args = CommandLine.arguments
do {
    guard args.count > 1 else { throw Failure("쓰는 법: plop-listen <파일> [ko-KR]") }
    guard #available(macOS 26.0, *) else { throw Failure("macOS 26 부터 받아쓸 수 있어요.") }
    try await listen(args[1], args.count > 2 ? args[2] : "ko-KR")
} catch {
    FileHandle.standardError.write(Data((error.localizedDescription + "\n").utf8))
    exit(1)
}
