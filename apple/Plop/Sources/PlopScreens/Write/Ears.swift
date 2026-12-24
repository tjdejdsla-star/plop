import AVFoundation
import PlopDesign
@preconcurrency import Speech
import SwiftUI

/// 말을 글로 받아 적는다. 이 기기가 스스로 들을 수 있으면 소리는 밖으로 나가지 않는다.
@Observable final class Ears {
    enum Problem {
        /// 마이크나 음성 인식을 꺼 두었다.
        case noMic, noSpeech
        /// 지금은 듣지 못한다.
        case away
        case broken
    }

    /// 첫 말 뒤 이만큼 조용하면 스스로 멈춘다(초).
    private static let quiet: TimeInterval = 3
    /// 한 번에 듣는 가장 긴 시간(초). 시스템의 받아쓰기는 1분에 끊긴다.
    private static let most: TimeInterval = 58

    private(set) var isOn = false
    /// 듣기 전에 있던 글에 들은 말을 이은 것.
    private(set) var words = ""
    /// 지금 목소리의 크기. 0 에서 1.
    private(set) var loudness = 0.0
    private(set) var problem: Problem?
    @ObservationIgnored private var mic: Mic?
    @ObservationIgnored private var run: Task<Void, Never>?

    func start(after text: String) {
        guard run == nil else { return }
        problem = nil
        words = text
        run = Task {
            await listen(after: text)
            // 그사이 그만두고 새로 듣기 시작했으면 그것은 새 것의 일이다
            if !Task.isCancelled { close() }
        }
    }

    /// 그만 듣는다. 마지막 말이 다 적힐 때까지 잠깐 더 받는다.
    func stop() {
        guard isOn else { return cut() }
        quieten()
        mic?.hush()
        Task { [mic] in
            try? await Task.sleep(for: .milliseconds(1200))
            mic?.stop()
        }
    }

    /// 지금 바로 끊는다. 적은 말은 남고 더 적히지 않는다.
    func cut() {
        run?.cancel()
        close()
    }

    func drop() {
        cut()
        problem = nil
    }

    private func quieten() {
        if isOn { isOn = false }
        if loudness != 0 { loudness = 0 }
    }

    private func close() {
        mic?.stop()
        mic = nil
        run = nil
        quieten()
    }

    private func listen(after text: String) async {
        guard await AVAudioApplication.requestRecordPermission() else { return problem = .noMic }
        guard await Self.isAllowed() else { return problem = .noSpeech }
        guard let recognizer = Self.recognizer else { return problem = .away }
        let mic = Mic()
        guard !Task.isCancelled, let heard = try? mic.start(recognizer) else { return problem = .broken }
        self.mic = mic
        isOn = true
        let watch = Task { await watch() }
        defer { watch.cancel() }
        // 오래 쉬면 받아 적던 글이 처음부터 다시 온다. 앞의 것을 굳혀 두고 뒤에 잇는다
        var (kept, last) = (text, "")
        for await piece in heard {
            guard !Task.isCancelled else { return }
            switch piece {
            case .loudness(let new): if isOn { loudness += (new - loudness) * 0.35 }
            case .words(let new):
                guard new != last else { continue }
                if new.count < last.count / 2 { kept = Self.join(kept, last) }
                last = new
                words = Self.join(kept, new)
                spoken = .now
            }
        }
    }

    @ObservationIgnored private var spoken: Date?

    /// 말이 멎었거나 너무 길어졌는지 본다.
    private func watch() async {
        let begun = Date.now
        spoken = nil
        while !Task.isCancelled, isOn {
            try? await Task.sleep(for: .milliseconds(250))
            guard !Task.isCancelled else { return }
            if -begun.timeIntervalSinceNow > Self.most || spoken.map({ -$0.timeIntervalSinceNow > Self.quiet }) ?? false { return stop() }
        }
    }

    private static func join(_ a: String, _ b: String) -> String {
        guard let end = a.last, !b.isEmpty else { return a + b }
        return end.isWhitespace ? a + b : "\(a) \(b)"
    }

    // MARK: 담아 둔 목소리

    /// 녹음 파일을 글로. 듣지 못하거나 너무 오래 걸리면 nil.
    static func read(_ url: URL) async -> String? {
        guard await isAllowed(), let recognizer else { return nil }
        let request = SFSpeechURLRecognitionRequest(url: url)
        request.shouldReportPartialResults = false
        request.addsPunctuation = true
        request.requiresOnDeviceRecognition = recognizer.supportsOnDeviceRecognition
        let (answers, pipe) = AsyncStream<String>.makeStream()
        let task = recognizer.recognitionTask(with: request) { @Sendable result, error in
            if let result, result.isFinal { pipe.yield(result.bestTranscription.formattedString) }
            if error != nil || result?.isFinal == true { pipe.finish() }
        }
        let limit = Task {
            try? await Task.sleep(for: .seconds(90))
            pipe.finish()
        }
        defer {
            limit.cancel()
            task.cancel()
        }
        for await said in answers { return said.isEmpty ? nil : said }
        return nil
    }

    private static var recognizer: SFSpeechRecognizer? {
        let mine = SFSpeechRecognizer(locale: Locale(identifier: Locale.preferredLanguages.first ?? "ko-KR")) ?? SFSpeechRecognizer(locale: Locale(identifier: "ko-KR"))
        return mine?.isAvailable == true ? mine : nil
    }

    private static func isAllowed() async -> Bool {
        await withCheckedContinuation { done in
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
    private var isHushed = false

    func start(_ recognizer: SFSpeechRecognizer) throws -> AsyncStream<Heard> {
        #if os(iOS)
        let session = AVAudioSession.sharedInstance()
        try session.setCategory(.record, mode: .measurement, options: .duckOthers)
        try session.setActive(true, options: .notifyOthersOnDeactivation)
        #endif
        let (stream, pipe) = AsyncStream<Heard>.makeStream(bufferingPolicy: .bufferingNewest(64))
        self.pipe = pipe
        request.requiresOnDeviceRecognition = recognizer.supportsOnDeviceRecognition
        request.shouldReportPartialResults = true
        request.addsPunctuation = true
        let input = engine.inputNode
        let format = input.outputFormat(forBus: 0)
        // 마이크가 없으면 0 이고, 그대로 받으려 하면 앱이 꺼진다
        guard format.sampleRate > 0 else { throw CancellationError() }
        input.installTap(onBus: 0, bufferSize: 2048, format: format) { @Sendable [request] buffer, _ in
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

    /// 마이크만 닫는다. 이미 들은 것은 마저 적힌다.
    func hush() {
        guard !isHushed else { return }
        isHushed = true
        engine.inputNode.removeTap(onBus: 0)
        engine.stop()
        request.endAudio()
        #if os(iOS)
        try? AVAudioSession.sharedInstance().setActive(false, options: .notifyOthersOnDeactivation)
        #endif
    }

    func stop() {
        hush()
        task?.cancel()
        pipe?.finish()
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

/// 듣지 못한 까닭을 창으로 알린다. 설정에서 고칠 수 있으면 그리로 데려간다.
struct EarsProblem: View {
    let problem: Ears.Problem
    /// 받아쓰기가 아니라 녹음인가.
    var isTape = false
    let close: () -> Void
    @State private var isShown = false
    @Environment(\.openURL) private var open

    var body: some View {
        Color.clear.frame(height: 0)
            .onAppear { isShown = true }
            .onChange(of: isShown) { if !isShown { close() } }
            .alert(isTape ? say("녹음하지 못했어요") : say("받아쓰지 못했어요"), isPresented: $isShown) {
                if let settings { Button(say("설정 열기")) { open(settings) } }
                Button(say("확인"), role: .cancel) {}
            } message: {
                Text(words)
            }
    }

    private var words: String {
        switch problem {
        case .noMic: say("설정에서 plop 이 마이크를 쓸 수 있게 켜 주세요")
        case .noSpeech: say("설정에서 plop 의 음성 인식을 켜 주세요")
        case .away: say("지금은 받아쓰기를 할 수 없어요")
        case .broken: say("마이크를 켜지 못했어요")
        }
    }

    private var settings: URL? {
        guard problem == .noMic || problem == .noSpeech else { return nil }
        #if os(macOS)
        return URL(string: "x-apple.systempreferences:com.apple.preference.security?\(problem == .noMic ? "Privacy_Microphone" : "Privacy_SpeechRecognition")")
        #else
        return URL(string: UIApplication.openSettingsURLString)
        #endif
    }
}

/// 듣는 동안 으뜸 단추 둘레로 번지는 고리.
struct HearRing: View {
    var body: some View {
        Circle().strokeBorder(Tone.strong, lineWidth: 2).padding(-2)
            .phaseAnimator([0.85, 1.3]) { ring, size in ring.scaleEffect(size).opacity(size > 1 ? 0 : 0.7) } animation: { _ in .easeOut(duration: 1.1) }
            .allowsHitTesting(false)
            .accessibilityHidden(true)
    }
}
