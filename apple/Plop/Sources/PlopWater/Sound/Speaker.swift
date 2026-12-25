import AVFoundation

/// 물소리의 결과 크기.
public nonisolated struct WaterSound: Equatable, Sendable {
    /// 물방울, 도토리, 구름섬.
    public enum Pack: String, CaseIterable, Sendable { case bubble = "gpt", acorn, island }
    public var pack = Pack.bubble
    /// 0 이면 소리가 없고 1 이 보통이다. 1.5 까지 키운다.
    public var volume = 1.0
    /// 밤에는 작고 부드럽게.
    public var isNight = false

    public init(pack: Pack = .bubble, volume: Double = 1, isNight: Bool = false) { (self.pack, self.volume, self.isNight) = (pack, volume, isNight) }
}

/// 물에서 일어난 일을 소리로 낸다.
final class Sounds {
    var setting = WaterSound()
    private var voice = Voice(), steps: [Voice.Name: Int] = [:]
    private let speaker = Speaker(), spots = Sounds.load()

    /// pan 은 화면 가운데에서 벗어난 만큼(-1~1).
    func play(_ item: Mind.Felt, pan: Double) {
        guard setting.volume > 0, let spots = spots[setting.pack.rawValue] else { return }
        let sound = voice.hear(item, at: CACurrentMediaTime()) { Double(spots[$0.rawValue]?.last ?? 6600) / Speaker.rate }
        if let sound { play(sound, pan: pan) }
    }

    func play(_ sound: Voice.Sound, pan: Double = 0) {
        guard setting.volume > 0, let places = spots[setting.pack.rawValue]?[sound.name.rawValue] else { return }
        let step = steps[sound.name, default: 0] % (places.count / 2)
        steps[sound.name] = step + 1
        let part = places[2 * step]..<places[2 * step] + places[2 * step + 1], setting = setting
        Task { await speaker.play(part, sound, pan: pan, setting) }
    }

    /// 소리 파일 속의 자리: 결 → 소리 → 시작과 길이.
    private static func load() -> [String: [String: [Int]]] {
        guard let url = Bundle.module.url(forResource: "sounds", withExtension: "json"), let data = try? Data(contentsOf: url) else { return [:] }
        return (try? JSONDecoder().decode([String: [String: [Int]]].self, from: data)) ?? [:]
    }
}

/// 설정에서 소리를 골라 볼 때 들려주는 짧은 보기. 글이 떠나고 답이 퍼지는 두 소리다.
public final class WaterSample {
    private let sounds = Sounds()
    private var next: Task<Void, Never>?

    public init() {}

    public func play(_ sound: WaterSound) {
        sounds.setting = sound
        sounds.play(.sent, pan: 0)
        next?.cancel()
        next = Task { [sounds] in
            try? await Task.sleep(for: .milliseconds(420))
            if !Task.isCancelled { sounds.play(.opened, pan: 0) }
        }
    }
}

/// 물방울 그림을 누를 때 나는 한 방울 소리.
public enum WaterTap {
    private static let sounds = Sounds()

    public static func play(_ sound: WaterSound) {
        sounds.setting = sound
        sounds.play(Voice.Sound(name: .drip, cut: 0, decibels: 0))
    }
}

/// 소리가 나가는 길. 한동안 소리가 없으면 스스로 쉰다.
private actor Speaker {
    static let rate = 44_100.0

    private var engine: AVAudioEngine?, tone: AVAudioUnitEQ?
    private var players: [AVAudioPlayerNode] = [], turn = 0
    private var samples: [Float] = [], pack: WaterSound.Pack?
    private var rest: Task<Void, Never>?

    func play(_ part: Range<Int>, _ sound: Voice.Sound, pan: Double, _ setting: WaterSound) {
        guard let engine = ready(), load(setting.pack), part.upperBound <= samples.count, let buffer = buffer(part, pan) else { return }
        let old = players[turn]
        turn = (turn + 1) % players.count
        let player = players[turn]
        player.stop()
        player.volume = Float(pow(10, (sound.decibels + .random(in: -1...1)) / 20))
        engine.mainMixerNode.outputVolume = Float(min(1, setting.volume) * (setting.isNight ? 0.6 : 1))
        tone?.globalGain = Float(20 * log10(max(1, setting.volume)))
        tone?.bands[1].bypass = !setting.isNight
        player.scheduleBuffer(buffer, completionHandler: nil)
        player.play()
        sleepLater()
        if sound.cut > 0 { Task { await fade(old, over: sound.cut) } }
    }

    private func fade(_ player: AVAudioPlayerNode, over time: Double) async {
        let from = player.volume
        for i in 1...4 {
            try? await Task.sleep(for: .seconds(time / 4))
            player.volume = from * Float(4 - i) / 4
        }
        player.stop()
    }

    /// 같은 소리도 할 때마다 높이가 아주 조금 다르다.
    private func buffer(_ part: Range<Int>, _ pan: Double) -> AVAudioPCMBuffer? {
        let speed = Double.random(in: 0.9925...1.0075), count = Int(Double(part.count - 1) / speed)
        guard let form = AVAudioFormat(standardFormatWithSampleRate: Self.rate, channels: 2),
              let made = AVAudioPCMBuffer(pcmFormat: form, frameCapacity: AVAudioFrameCount(count)), let out = made.floatChannelData else { return nil }
        made.frameLength = AVAudioFrameCount(count)
        let angle = (1 + 0.7 * pan.held(-1, 1)) * .pi / 4, left = Float(cos(angle) * 2.0.squareRoot()), right = Float(sin(angle) * 2.0.squareRoot())
        for i in 0..<count {
            let at = Double(i) * speed, k = part.lowerBound + Int(at), f = Float(at - at.rounded(.down))
            let v = samples[k] + (samples[k + 1] - samples[k]) * f
            out[0][i] = v * left
            out[1][i] = v * right
        }
        return made
    }

    private func load(_ wanted: WaterSound.Pack) -> Bool {
        guard wanted != pack else { return true }
        guard let url = Bundle.module.url(forResource: "sound-\(wanted.rawValue)", withExtension: "caf"), let file = try? AVAudioFile(forReading: url),
              let buffer = AVAudioPCMBuffer(pcmFormat: file.processingFormat, frameCapacity: AVAudioFrameCount(file.length)),
              (try? file.read(into: buffer)) != nil, let data = buffer.floatChannelData else { return false }
        samples = Array(UnsafeBufferPointer(start: data[0], count: Int(buffer.frameLength)))
        pack = wanted
        return true
    }

    /// 소리 길을 연다. 녹음 중이면 끼어들지 않는다.
    private func ready() -> AVAudioEngine? {
        #if os(iOS)
        let session = AVAudioSession.sharedInstance()
        guard session.category != .record, session.category != .playAndRecord else { return nil }
        if engine?.isRunning != true {
            try? session.setCategory(.ambient, options: .mixWithOthers)
            try? session.setPreferredIOBufferDuration(0.005)
            try? session.setActive(true)
        }
        #endif
        let engine = engine ?? make()
        self.engine = engine
        if !engine.isRunning { do { try engine.start() } catch { return nil } }
        return engine
    }

    /// 낮은 울림을 걷고, 겹쳐도 깨지지 않게 눌러 준다.
    private func make() -> AVAudioEngine {
        let made = AVAudioEngine(), form = AVAudioFormat(standardFormatWithSampleRate: Self.rate, channels: 2)
        players = (0..<3).map { _ in AVAudioPlayerNode() }
        for player in players {
            made.attach(player)
            made.connect(player, to: made.mainMixerNode, format: form)
        }
        let out = made.mainMixerNode.outputFormat(forBus: 0)
        guard out.channelCount > 0, out.sampleRate > 0 else { return made }
        let tone = AVAudioUnitEQ(numberOfBands: 2)
        (tone.bands[0].filterType, tone.bands[0].frequency, tone.bands[0].bypass) = (.highPass, 100, false)
        (tone.bands[1].filterType, tone.bands[1].frequency, tone.bands[1].gain, tone.bands[1].bypass) = (.highShelf, 4000, -3, true)
        let limit = AVAudioUnitEffect(audioComponentDescription: AudioComponentDescription(
            componentType: kAudioUnitType_Effect, componentSubType: kAudioUnitSubType_PeakLimiter,
            componentManufacturer: kAudioUnitManufacturer_Apple, componentFlags: 0, componentFlagsMask: 0
        ))
        made.attach(tone)
        made.attach(limit)
        made.connect(made.mainMixerNode, to: tone, format: out)
        made.connect(tone, to: limit, format: out)
        made.connect(limit, to: made.outputNode, format: out)
        AudioUnitSetParameter(limit.audioUnit, kLimiterParam_AttackTime, kAudioUnitScope_Global, 0, 0.002, 0)
        AudioUnitSetParameter(limit.audioUnit, kLimiterParam_DecayTime, kAudioUnitScope_Global, 0, 0.08, 0)
        self.tone = tone
        return made
    }

    private func sleepLater() {
        rest?.cancel()
        rest = Task {
            try? await Task.sleep(for: .seconds(90))
            guard !Task.isCancelled else { return }
            engine?.pause()
        }
    }
}
