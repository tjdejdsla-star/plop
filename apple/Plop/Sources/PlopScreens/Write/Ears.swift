import AVFoundation
import PlopDesign
import Speech
import SwiftUI

/// 말을 글로 받아 적는다. 소리는 이 기기 밖으로 나가지 않는다.
@Observable final class Ears {
    enum Problem { case closed, missing, broken }

    private(set) var isOn = false
    /// 듣기 전에 있던 글에 들은 말을 이은 것.
    private(set) var words = ""
    /// 지금 목소리의 크기. 0 에서 1.
    private(set) var loudness = 0.0
    /// 물결로 그릴 지난 크기들.
    private(set) var wave: [Double] = []
    private(set) var problem: Problem?
    @ObservationIgnored private var mic: Mic?
    @ObservationIgnored private var run: Task<Void, Never>?

    func start(after text: String) {
        guard run == nil else { return }
        problem = nil
        words = text
        run = Task {
            await listen(after: text)
            close()
        }
    }

    /// 그만 듣는다. 적은 말은 남는다.
    func stop() {
        run?.cancel()
        close()
    }

    func drop() {
        stop()
        problem = nil
    }

    private func close() {
        mic?.stop()
        mic = nil
        run = nil
        if isOn { isOn = false }
        if loudness != 0 { loudness = 0 }
        wave = []
    }

    private func listen(after text: String) async {
        guard await Self.isAllowed() else { return problem = .closed }
        let locale = Locale(identifier: Locale.preferredLanguages.first ?? "ko-KR")
        guard let recognizer = SFSpeechRecognizer(locale: locale), recognizer.supportsOnDeviceRecognition else { return problem = .missing }
        let mic = Mic()
        guard !Task.isCancelled, let heard = try? mic.start(recognizer) else { return problem = .broken }
        self.mic = mic
        isOn = true
        // 오래 쉬면 받아 적던 글이 처음부터 다시 온다. 앞의 것을 굳혀 두고 뒤에 잇는다
        var (kept, last) = (text, "")
        for await piece in heard {
            guard !Task.isCancelled else { return }
            switch piece {
            case .loudness(let new):
                loudness = new
                wave = wave.suffix(47) + [new]
            case .words(let new):
                if new.count < last.count / 2 { kept = Self.join(kept, last) }
                last = new
                words = Self.join(kept, new)
            }
        }
    }

    private static func join(_ a: String, _ b: String) -> String {
        guard let end = a.last, !b.isEmpty else { return a + b }
        return end.isWhitespace ? a + b : "\(a) \(b)"
    }

    private static func isAllowed() async -> Bool {
        guard await AVAudioApplication.requestRecordPermission() else { return false }
        return await withCheckedContinuation { done in
            SFSpeechRecognizer.requestAuthorization { @Sendable in done.resume(returning: $0 == .authorized) }
        }
    }
}

/// 마이크와 받아쓰기. 소리는 오디오 줄에서 오고, 읽은 것만 밖으로 흘려보낸다.
private nonisolated final class Mic: @unchecked Sendable {
    enum Heard: Sendable { case loudness(Double), words(String) }

    private let engine = AVAudioEngine()
    private let request = SFSpeechAudioBufferRecognitionRequest()
    private var task: SFSpeechRecognitionTask?
    private var pipe: AsyncStream<Heard>.Continuation?

    func start(_ recognizer: SFSpeechRecognizer) throws -> AsyncStream<Heard> {
        #if os(iOS)
        let session = AVAudioSession.sharedInstance()
        try session.setCategory(.record, mode: .measurement, options: .duckOthers)
        try session.setActive(true, options: .notifyOthersOnDeactivation)
        #endif
        let (stream, pipe) = AsyncStream<Heard>.makeStream(bufferingPolicy: .bufferingNewest(64))
        self.pipe = pipe
        request.requiresOnDeviceRecognition = true
        request.shouldReportPartialResults = true
        request.addsPunctuation = true
        let input = engine.inputNode
        input.installTap(onBus: 0, bufferSize: 2048, format: input.outputFormat(forBus: 0)) { @Sendable [request] buffer, _ in
            request.append(buffer)
            pipe.yield(.loudness(Self.loudness(buffer)))
        }
        task = recognizer.recognitionTask(with: request) { @Sendable result, error in
            if let result { pipe.yield(.words(result.bestTranscription.formattedString)) }
            if error != nil || result?.isFinal == true { pipe.finish() }
        }
        engine.prepare()
        try engine.start()
        return stream
    }

    func stop() {
        engine.inputNode.removeTap(onBus: 0)
        engine.stop()
        request.endAudio()
        task?.cancel()
        pipe?.finish()
        #if os(iOS)
        try? AVAudioSession.sharedInstance().setActive(false, options: .notifyOthersOnDeactivation)
        #endif
    }

    /// 조용하면 0, 가까이서 말하면 1 쯤.
    private static func loudness(_ buffer: AVAudioPCMBuffer) -> Double {
        guard let samples = buffer.floatChannelData?[0], buffer.frameLength > 0 else { return 0 }
        var sum: Float = 0
        for i in 0..<Int(buffer.frameLength) { sum += samples[i] * samples[i] }
        let level = 20 * log10(max(sqrt(Double(sum) / Double(buffer.frameLength)), 0.000_01))
        return min(max((level + 52) / 40, 0), 1)
    }
}

/// 듣는 동안의 물결.
struct Wave: View {
    let ears: Ears

    var body: some View {
        let wave = ears.wave
        Canvas { space, size in
            let step: CGFloat = 6
            for (index, level) in wave.reversed().enumerated() {
                let x = size.width - CGFloat(index) * step - 3
                guard x > 0 else { break }
                let tall = max(3, CGFloat(level) * size.height)
                let bar = CGRect(x: x - 1.5, y: (size.height - tall) / 2, width: 3, height: tall)
                space.fill(Path(roundedRect: bar, cornerRadius: 1.5), with: .color(Tone.strong))
            }
        }
        .frame(height: 26)
        .padding(.bottom, Space.small)
        .accessibilityLabel(say("듣고 있어요"))
    }
}

/// 듣지 못하는 까닭과 할 일.
struct EarsProblem: View {
    let problem: Ears.Problem
    let close: () -> Void
    @Environment(\.openURL) private var open

    var body: some View {
        HStack(spacing: Space.small) {
            Text(words).type(.sub).foregroundStyle(Tone.muted).frame(maxWidth: .infinity, alignment: .leading)
            if problem != .broken, let url { GlassButton(say("설정 열기"), size: .small) { open(url) } }
            DropButton(words: say("닫기"), action: close).keyboardShortcut(.cancelAction)
        }
        .padding(.bottom, Space.small)
    }

    private var words: String {
        switch problem {
        case .closed: say("마이크나 받아쓰기가 꺼져 있어요")
        case .missing: say("이 기기에서 받아 적을 수 있게 받아쓰기를 켜 주세요")
        case .broken: say("마이크를 열지 못했어요")
        }
    }

    private var url: URL? {
        #if os(macOS)
        URL(string: problem == .closed ? "x-apple.systempreferences:com.apple.preference.security?Privacy_Microphone" : "x-apple.systempreferences:com.apple.Keyboard-Settings.extension")
        #else
        URL(string: UIApplication.openSettingsURLString)
        #endif
    }
}
