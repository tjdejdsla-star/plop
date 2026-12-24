import AVKit
import PlopData
import PlopDesign
import PlopStore
import SwiftUI

/// 영상을 크게. 보려고 연 것이라 열자마자 튼다. 화면을 나가면 멈춘다.
struct FilmStage: View {
    let media: Media
    @Environment(Plop.self) private var plop
    @State private var id = UUID()
    @State private var player: AVPlayer?
    @State private var isLost = false

    var body: some View {
        ZStack {
            if let player {
                Film(player: player).background(.black)
            } else if isLost {
                Blank(say("이 기기에서 재생할 수 없는 형식이에요"), .video) { GlassButton(say("다시 해 보기"), .retry) { Task { await open() } } }
            } else {
                Opening()
            }
        }
        .frame(maxWidth: .infinity, maxHeight: .infinity)
        .ignoresSafeArea(edges: .bottom)
        .task(id: media) { await open() }
        .onChange(of: plop.media.speaker.now) { _, now in if let now, now != id { player?.pause() } }
        .onDisappear {
            player?.pause()
            plop.media.speaker.leave(id)
        }
    }

    private func open() async {
        (player, isLost) = (nil, false)
        guard let asset = plop.media.film(media), (try? await asset.load(.isPlayable)) == true else {
            isLost = !Task.isCancelled
            return
        }
        guard !Task.isCancelled else { return }
        let new = plop.media.speaker.player(asset)
        plop.media.speaker.take(id)
        player = new
        new.play()
    }
}

/// 크게 볼 것이 오는 동안.
struct Opening: View {
    var body: some View {
        VStack(spacing: 14) {
            PlopDesign.Mark.running.scaleEffect(1.4)
            Text(say("여는 중이에요")).type(.value, .regular).foregroundStyle(Tone.muted)
        }
        .frame(maxWidth: .infinity, maxHeight: .infinity)
    }
}

/// 시스템의 영상 틀. SwiftUI 의 `VideoPlayer` 는 이 macOS 의 꾸러미 안에서 켜자마자 앱을 끝내서 바로 부른다.
#if os(macOS)
struct Film: NSViewRepresentable {
    let player: AVPlayer

    func makeNSView(context: Context) -> AVPlayerView {
        let view = AVPlayerView()
        view.controlsStyle = .inline
        view.showsFullScreenToggleButton = true
        view.videoGravity = .resizeAspect
        view.player = player
        return view
    }

    // 화면을 바꾸는 도중에 재생기를 빼면 재생 단추가 꺼지며 다음 초점을 찾다가 앱이 죽는다. 바뀐 뒤에 뺀다
    func updateNSView(_ view: AVPlayerView, context: Context) {
        guard view.player !== player else { return }
        Task { [player] in view.player = player }
    }

    static func dismantleNSView(_ view: AVPlayerView, coordinator: ()) {
        view.player?.pause()
        Task { view.player = nil }
    }
}
#else
struct Film: UIViewControllerRepresentable {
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

/// 소리를 크게. 틀고 멈추고 자리를 옮긴다.
struct SoundStage: View {
    let media: Media
    let name: String
    let ending: String?
    @Environment(Plop.self) private var plop
    @State private var deck = Deck()
    @Environment(\.thud) private var thud

    var body: some View {
        VStack(spacing: 22) {
            Circle().fill(Tone.well).strokeBorder(CardInk.line, lineWidth: 1).frame(width: 84, height: 84)
                .overlay { Glyph(.wave, 32, .light).foregroundStyle(Tone.strong) }
            VStack(spacing: 6) {
                Text(name).type(.head).foregroundStyle(Tone.strong).multilineTextAlignment(.center).lineLimit(2)
                if let ending {
                    Text(verbatim: ending).font(.system(size: 11, weight: .semibold, design: .monospaced)).foregroundStyle(Tone.muted)
                        .padding(.horizontal, 8).padding(.vertical, 3).background(Tone.well, in: Capsule())
                }
            }
            .padding(.horizontal, 28)
            VStack(spacing: 8) {
                DeckSlider(deck: deck)
                HStack {
                    Text(verbatim: Deck.clock(deck.at))
                    Spacer()
                    Text(verbatim: Deck.clock(deck.length))
                }
                .type(12, .regular).foregroundStyle(Tone.muted).monospacedDigit()
            }
            .frame(maxWidth: 340)
            .padding(.horizontal, 32)
            if deck.isLost { Text(say("재생하지 못했어요")).type(.sub).foregroundStyle(Tone.muted) }
            Button {
                thud()
                Task {
                    await deck.load(media, from: plop.media)
                    deck.toggle()
                }
            } label: {
                Image(systemName: deck.isPlaying ? "pause.fill" : "play.fill").font(.system(size: 22, weight: .semibold)).foregroundStyle(Tone.inverse)
                    .offset(x: deck.isPlaying ? 0 : 2)
                    .frame(width: 60, height: 60).background(Tone.strong, in: Circle())
            }
            .buttonStyle(DimStyle())
            .keyboardShortcut(.space, modifiers: [])
            .accessibilityLabel(deck.isPlaying ? say("일시정지") : say("재생"))
        }
        .frame(maxWidth: .infinity, maxHeight: .infinity)
        .task(id: media) { await deck.load(media, from: plop.media) }
        .onChange(of: plop.media.speaker.now) { _, now in deck.yield(to: now) }
        .onDisappear { deck.stop() }
    }
}
