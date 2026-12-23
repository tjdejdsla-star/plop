import AVFoundation

/// 알림 소리. 본체는 등급마다 `plop-n1.caf` … `plop-n4.caf` 를 부르고, 앱은 고른 결의 물소리를 그 이름으로 떼어 둔다.
public nonisolated enum Bells {
    /// 내 차례, 때가 된 알림, 멈춘 일, 끝난 일.
    private static let names = ["plop-n1.caf": Voice.Name.answer, "plop-n2.caf": .join, "plop-n3.caf": .burst, "plop-n4.caf": .done]

    /// iOS 와 macOS 는 앱의 `Library/Sounds` 에서 소리를 찾는다. 이미 그 결로 떼어 두었으면 아무것도 하지 않는다.
    @concurrent public static func lay(_ pack: WaterSound.Pack, in folder: URL = .libraryDirectory.appending(path: "Sounds")) async {
        let mark = folder.appending(path: ".plop")
        guard (try? String(contentsOf: mark, encoding: .utf8)) != pack.rawValue, let spots = spots(pack),
            let whole = Bundle.module.url(forResource: "sound-\(pack.rawValue)", withExtension: "caf")
        else { return }
        do {
            try FileManager.default.createDirectory(at: folder, withIntermediateDirectories: true)
            for (file, name) in names {
                guard let spot = spots[name.rawValue], spot.count > 1 else { continue }
                try cut(whole, from: spot[0], count: spot[1], to: folder.appending(path: file))
            }
            try pack.rawValue.write(to: mark, atomically: true, encoding: .utf8)
        } catch {
            // 소리가 없으면 iOS 가 기본 소리를 낸다. 다음에 켤 때 다시 해 본다
        }
    }

    private static func spots(_ pack: WaterSound.Pack) -> [String: [Int]]? {
        guard let url = Bundle.module.url(forResource: "sounds", withExtension: "json"), let data = try? Data(contentsOf: url) else { return nil }
        return (try? JSONDecoder().decode([String: [String: [Int]]].self, from: data))?[pack.rawValue]
    }

    private static func cut(_ whole: URL, from start: Int, count: Int, to file: URL) throws {
        let source = try AVAudioFile(forReading: whole)
        guard let part = AVAudioPCMBuffer(pcmFormat: source.processingFormat, frameCapacity: AVAudioFrameCount(count)) else { return }
        source.framePosition = AVAudioFramePosition(start)
        try source.read(into: part, frameCount: AVAudioFrameCount(count))
        let form: [String: Any] = [
            AVFormatIDKey: kAudioFormatLinearPCM, AVSampleRateKey: source.processingFormat.sampleRate,
            AVNumberOfChannelsKey: source.processingFormat.channelCount, AVLinearPCMBitDepthKey: 16, AVLinearPCMIsFloatKey: false,
        ]
        try? FileManager.default.removeItem(at: file)
        try AVAudioFile(forWriting: file, settings: form).write(from: part)
    }
}
