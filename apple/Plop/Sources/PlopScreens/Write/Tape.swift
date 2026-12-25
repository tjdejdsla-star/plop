import AVFoundation
import PlopDesign
import SwiftUI

/// 목소리를 그대로 담아 붙인다. 받아 적는 것은 `Ears`.
@Observable final class Tape {
    /// 한 번에 담을 수 있는 가장 긴 시간(초).
    private static let most: TimeInterval = 600

    private(set) var isOn = false
    private(set) var seconds = 0
    private(set) var problem: Ears.Problem?
    @ObservationIgnored private var recorder: AVAudioRecorder?
    @ObservationIgnored private var run: Task<Void, Never>?

    func start() {
        guard run == nil else { return }
        problem = nil
        run = Task {
            guard await AVAudioApplication.requestRecordPermission() else { return fail(.noMic) }
            guard !Task.isCancelled, open() else { return fail(.broken) }
            while !Task.isCancelled, let recorder, recorder.isRecording {
                let now = Int(recorder.currentTime)
                if now != seconds { seconds = now }
                try? await Task.sleep(for: .milliseconds(500))
            }
        }
    }

    /// 담은 것. 1초가 안 되면 없는 것으로 본다.
    func stop() -> (url: URL, seconds: Int)? {
        guard let recorder, isOn else { return nil }
        // 저절로 멈춘 뒤에는 녹음기가 0 을 돌려준다
        let length = max(Int(recorder.currentTime.rounded()), seconds)
        close()
        guard length >= 1 else {
            recorder.deleteRecording()
            return nil
        }
        return (recorder.url, length)
    }

    /// 담던 것을 버린다.
    func drop() {
        problem = nil
        guard let recorder else { return }
        close()
        recorder.deleteRecording()
    }

    private func fail(_ why: Ears.Problem) {
        problem = why
        run = nil
    }

    private func open() -> Bool {
        let when = Date.now.formatted(.verbatim("\(hour: .twoDigits(clock: .twentyFourHour, hourCycle: .zeroBased))\(minute: .twoDigits)", timeZone: .current, calendar: .current))
        let url = URL.temporaryDirectory.appending(path: "\(say("녹음")) \(when).m4a")
        let setting: [String: Any] = [
            AVFormatIDKey: Int(kAudioFormatMPEG4AAC), AVSampleRateKey: 32_000, AVNumberOfChannelsKey: 1, AVEncoderBitRateKey: 48_000,
        ]
        #if os(iOS)
        let session = AVAudioSession.sharedInstance()
        try? session.setCategory(.record, mode: .default)
        try? session.setActive(true)
        #endif
        guard let new = try? AVAudioRecorder(url: url, settings: setting), new.record(forDuration: Self.most) else { return false }
        recorder = new
        seconds = 0
        isOn = true
        return true
    }

    private func close() {
        run?.cancel()
        run = nil
        recorder?.stop()
        recorder = nil
        isOn = false
        #if os(iOS)
        try? AVAudioSession.sharedInstance().setActive(false, options: .notifyOthersOnDeactivation)
        #endif
    }
}

/// 담는 동안 글 자리에 보이는 줄.
struct TapeLine: View {
    let tape: Tape

    var body: some View {
        HStack(spacing: 10) {
            Circle().fill(Tone.strong).frame(width: 8, height: 8)
            Text(Duration.seconds(tape.seconds), format: .time(pattern: .minuteSecond)).font(.system(size: 17).monospacedDigit()).foregroundStyle(Tone.strong)
            Spacer(minLength: 0)
            Button { tape.drop() } label: { Text(say("취소")).type(.value).foregroundStyle(Tone.faint).frame(minHeight: 28).contentShape(Rectangle()) }
                .buttonStyle(.plain)
                .accessibilityLabel(say("녹음 버리기"))
        }
        .accessibilityElement(children: .contain)
        .accessibilityLabel(say("녹음 중"))
    }
}
