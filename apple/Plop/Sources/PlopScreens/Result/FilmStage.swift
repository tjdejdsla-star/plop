import AVKit
import PlopData
import PlopDesign
import PlopStore
import SwiftUI

/// 영상. 저절로 틀지 않는다. 화면을 나가면 멈춘다.
struct FilmStage: View {
    let media: Media
    @Environment(Plop.self) private var plop
    @State private var player: AVPlayer?

    var body: some View {
        ZStack {
            if let player { Film(player: player) } else { Skeleton(height: 220, radius: Round.large).frame(maxWidth: 420) }
        }
        .clipShape(RoundedRectangle(cornerRadius: Round.medium, style: .continuous))
        .frame(maxWidth: 1100, maxHeight: .infinity)
        .padding(Space.large)
        .task(id: media) { player = plop.media.film(media).map { AVPlayer(playerItem: AVPlayerItem(asset: $0)) } }
        .onDisappear { player?.pause() }
    }
}

/// 시스템의 영상 틀. SwiftUI 의 `VideoPlayer` 는 이 macOS 의 꾸러미 안에서 켜자마자 앱을 끝내서 바로 부른다.
#if os(macOS)
private struct Film: NSViewRepresentable {
    let player: AVPlayer

    func makeNSView(context: Context) -> AVPlayerView {
        let view = AVPlayerView()
        view.controlsStyle = .inline
        view.showsFullScreenToggleButton = true
        view.videoGravity = .resizeAspect
        view.player = player
        return view
    }

    func updateNSView(_ view: AVPlayerView, context: Context) {
        if view.player !== player { view.player = player }
    }
}
#else
private struct Film: UIViewControllerRepresentable {
    let player: AVPlayer

    func makeUIViewController(context: Context) -> AVPlayerViewController {
        let screen = AVPlayerViewController()
        screen.player = player
        return screen
    }

    func updateUIViewController(_ screen: AVPlayerViewController, context: Context) {
        if screen.player !== player { screen.player = player }
    }
}
#endif

/// 소리. 틀고 멈추고 자리를 옮긴다.
struct SoundStage: View {
    let media: Media
    let name: String
    @Environment(Plop.self) private var plop
    @State private var deck = Deck()

    var body: some View {
        VStack(spacing: Space.wide) {
            Glyph(.wave, 52, .light).foregroundStyle(deck.isPlaying ? Tone.strong : Tone.trace)
            Text(name).type(.head).foregroundStyle(Tone.strong).multilineTextAlignment(.center)
            VStack(spacing: Space.tight) {
                Slider(value: Binding { deck.at } set: { deck.seek($0) }, in: 0...max(deck.length, 0.1)).tint(Tone.strong).disabled(deck.length == 0)
                HStack {
                    Text(clock(deck.at))
                    Spacer()
                    Text(clock(deck.length))
                }
                .type(.sub).foregroundStyle(Tone.faint).monospacedDigit()
            }
            Button { deck.toggle() } label: {
                Image(systemName: deck.isPlaying ? "pause.fill" : "play.fill").font(.system(size: 22)).foregroundStyle(Tone.inverse)
                    .frame(width: 60, height: 60).background(Tone.strong, in: Circle())
            }
            .buttonStyle(DimStyle())
            .accessibilityLabel(deck.isPlaying ? say("멈추기") : say("듣기"))
        }
        .frame(maxWidth: 380)
        .padding(Space.wide)
        .task(id: media) { await deck.load(plop.media.film(media)) }
        .onDisappear { deck.stop() }
    }

    private func clock(_ seconds: Double) -> String { Duration.seconds(seconds.rounded(.down)).formatted(.time(pattern: .minuteSecond)) }
}

/// 소리 하나를 트는 기계.
@Observable private final class Deck {
    private(set) var isPlaying = false
    private(set) var at = 0.0
    private(set) var length = 0.0
    @ObservationIgnored private var player: AVPlayer?
    @ObservationIgnored private var watch: Any?

    func load(_ asset: AVURLAsset?) async {
        stop()
        guard let asset else { return }
        let player = AVPlayer(playerItem: AVPlayerItem(asset: asset))
        self.player = player
        watch = player.addPeriodicTimeObserver(forInterval: CMTime(value: 1, timescale: 5), queue: .main) { [weak self] time in
            MainActor.assumeIsolated { self?.tick(time.seconds) }
        }
        length = (try? await asset.load(.duration)).map(\.seconds).flatMap { $0.isFinite ? $0 : nil } ?? 0
    }

    func toggle() {
        if !isPlaying, length > 0, at >= length - 0.2 { seek(0) }
        isPlaying.toggle()
        if isPlaying { player?.play() } else { player?.pause() }
    }

    func seek(_ seconds: Double) {
        at = seconds
        player?.seek(to: CMTime(seconds: seconds, preferredTimescale: 600), toleranceBefore: .zero, toleranceAfter: .zero)
    }

    func stop() {
        player?.pause()
        if let watch { player?.removeTimeObserver(watch) }
        (watch, player, isPlaying) = (nil, nil, false)
    }

    private func tick(_ seconds: Double) {
        guard isPlaying else { return }
        at = seconds
        if length > 0, seconds >= length - 0.05 { isPlaying = false }
    }
}
