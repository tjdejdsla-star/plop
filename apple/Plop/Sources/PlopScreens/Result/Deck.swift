import AVFoundation
import PlopData
import PlopDesign
import PlopStore
import SwiftUI

/// 소리 하나를 트는 기계. 카드 안의 작은 것과 크게 보는 화면이 같은 것을 쓴다.
@Observable final class Deck {
    private(set) var isPlaying = false
    private(set) var isLoading = false
    /// 받지 못했거나 이 기기가 모르는 소리.
    private(set) var isLost = false
    private(set) var at = 0.0
    private(set) var length = 0.0
    @ObservationIgnored private let id = UUID()
    @ObservationIgnored private var player: AVPlayer?
    @ObservationIgnored private var watch: Any?
    @ObservationIgnored private var speaker: Speaker?

    /// 틀 준비. 이미 했으면 그대로 둔다.
    func load(_ media: Media, from loader: Loader) async {
        guard player == nil, !isLoading else { return }
        (isLoading, isLost) = (true, false)
        defer { isLoading = false }
        guard let asset = loader.film(media), (try? await asset.load(.isPlayable)) == true else {
            isLost = true
            return
        }
        let seconds = (try? await asset.load(.duration))?.seconds ?? 0
        guard !Task.isCancelled else { return }
        length = seconds.isFinite ? seconds : 0
        speaker = loader.speaker
        let player = loader.speaker.player(asset)
        self.player = player
        watch = player.addPeriodicTimeObserver(forInterval: CMTime(value: 1, timescale: 8), queue: .main) { [weak self] time in
            MainActor.assumeIsolated { self?.tick(time.seconds) }
        }
    }

    func toggle() {
        guard let player else { return }
        if isPlaying { return pause() }
        if length > 0, at >= length - 0.1 { seek(0) }
        speaker?.take(id)
        isPlaying = true
        player.play()
    }

    func seek(_ seconds: Double) {
        at = seconds
        player?.seek(to: CMTime(seconds: seconds, preferredTimescale: 600), toleranceBefore: .zero, toleranceAfter: .zero)
    }

    /// 다른 것이 소리를 내기 시작했으면 멈춘다.
    func yield(to other: UUID?) {
        if isPlaying, let other, other != id { pause() }
    }

    func stop() {
        pause()
        if let watch { player?.removeTimeObserver(watch) }
        (watch, player) = (nil, nil)
    }

    private func pause() {
        player?.pause()
        isPlaying = false
        speaker?.leave(id)
    }

    private func tick(_ seconds: Double) {
        guard isPlaying, seconds.isFinite else { return }
        at = seconds
        // 끝까지 들었으면 처음으로
        if length > 0, seconds >= length - 0.05 {
            pause()
            seek(0)
        }
    }

    /// "1:05"
    static func clock(_ seconds: Double) -> String {
        let whole = Int(max(0, seconds.isFinite ? seconds : 0))
        return "\(whole / 60):\(String(format: "%02d", whole % 60))"
    }
}

/// 어디까지 들었는지. 밀어서 옮긴다.
struct DeckSlider: View {
    let deck: Deck

    var body: some View {
        Slider(value: Binding { min(deck.at, max(deck.length, 0.1)) } set: { deck.seek($0) }, in: 0...max(deck.length, 0.1))
            .tint(Tone.strong)
            .disabled(deck.length == 0)
            .accessibilityLabel(say("들은 자리"))
    }
}
