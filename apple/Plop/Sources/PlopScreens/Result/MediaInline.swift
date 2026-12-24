import AVKit
import PlopData
import PlopDesign
import PlopStore
import SwiftUI

/// 카드 안의 영상. 누르면 그 자리에서 튼다.
struct FilmInline: View {
    let show: Show
    let media: Media
    /// 카드의 너비.
    let room: CGFloat
    @State private var id = UUID()
    @State private var player: AVPlayer?
    @State private var still: CGImage?
    @State private var ratio = 16.0 / 9
    @State private var isLoading = false
    @State private var fault: String?
    @Environment(Plop.self) private var plop
    @Environment(\.photos) private var photos
    @Environment(\.go) private var go
    @Environment(\.thud) private var thud

    var body: some View {
        VStack(alignment: .leading, spacing: 7) {
            if let player { screen(player) } else { cover }
            if let fault { Text(fault).type(.sub).foregroundStyle(CardInk.mute) }
        }
        .onChange(of: plop.media.speaker.now) { _, now in if let now, now != id { player?.pause() } }
        .onDisappear {
            player?.pause()
            plop.media.speaker.leave(id)
        }
    }

    private var shape: RoundedRectangle { RoundedRectangle(cornerRadius: 18, style: .continuous) }

    private func height(_ most: CGFloat) -> CGFloat { min(max((room > 0 ? room : 320) / ratio, 160), most) }

    private var cover: some View {
        Button { thud(); Task { await play() } } label: {
            ZStack {
                Tone.well
                if let still { Image(decorative: still, scale: 1).resizable().scaledToFit().transition(.opacity) }
                Circle().fill(.black.opacity(0.45)).frame(width: 56, height: 56).overlay {
                    if isLoading {
                        ProgressView().tint(.white)
                    } else {
                        Image(systemName: "play.fill").font(.system(size: 20)).foregroundStyle(.white).offset(x: 2)
                    }
                }
            }
            .frame(height: height(260))
            .clipShape(shape)
            .overlay { shape.strokeBorder(CardInk.line, lineWidth: 1) }
            .contentShape(shape)
        }
        .buttonStyle(DimStyle())
        .disabled(isLoading)
        .accessibilityLabel(fault == nil ? say("결과 영상, 누르면 재생해요") : say("영상 다시 재생"))
        .task(id: show.id) {
            guard let address = Poster.address(show, wide: room > 440), let picture = await photos.image(address, pixels: 1024) else { return }
            ratio = Double(picture.width) / Double(max(picture.height, 1))
            withAnimation(Move.small) { still = picture }
        }
    }

    private func screen(_ player: AVPlayer) -> some View {
        Film(player: player)
            .frame(height: height(280))
            .background(.black)
            .clipShape(shape)
            .overlay(alignment: .topTrailing) {
                Button {
                    player.pause()
                    go(.show(show))
                } label: {
                    Glyph(.widen, 12, .semibold).foregroundStyle(Tone.strong).frame(width: 30, height: 30).glass(Circle(), interactive: true)
                        .contentShape(Circle())
                }
                .buttonStyle(.plain)
                .padding(10)
                .accessibilityLabel(say("영상 크게 보기"))
            }
    }

    private func play() async {
        guard !isLoading else { return }
        (isLoading, fault) = (true, nil)
        defer { isLoading = false }
        guard let asset = plop.media.film(media) else { return }
        do {
            guard try await asset.load(.isPlayable) else {
                fault = say("이 기기에서 재생할 수 없는 형식이에요")
                return
            }
        } catch {
            fault = say("영상을 받지 못했어요. 다시 눌러 주세요")
            return
        }
        if let track = try? await asset.loadTracks(withMediaType: .video).first, let (size, turn) = try? await track.load(.naturalSize, .preferredTransform) {
            let box = CGRect(origin: .zero, size: size).applying(turn)
            if box.width != 0, box.height != 0 { ratio = abs(box.width / box.height) }
        }
        guard !Task.isCancelled else { return }
        let new = plop.media.speaker.player(asset)
        plop.media.speaker.take(id)
        withAnimation(Move.small) { player = new }
        new.play()
    }
}

/// 카드 안의 소리. 틀기 전에는 이름만, 튼 뒤에는 들은 자리까지.
struct SoundInline: View {
    let show: Show
    let media: Media
    @State private var deck = Deck()
    @Environment(Plop.self) private var plop
    @Environment(\.go) private var go
    @Environment(\.thud) private var thud

    var body: some View {
        let shape = RoundedRectangle(cornerRadius: 18, style: .continuous)
        VStack(alignment: .leading, spacing: 10) {
            HStack(spacing: 12) {
                key
                VStack(alignment: .leading, spacing: 2) {
                    Text(show.caption ?? show.title).type(.value, .medium).foregroundStyle(Tone.strong).lineLimit(1)
                    state.foregroundStyle(CardInk.mute)
                }
                Spacer(minLength: 4)
                Button {
                    deck.stop()
                    go(.show(show))
                } label: {
                    Glyph(.widen, 12, .medium).foregroundStyle(CardInk.mute).frame(width: 30, height: 30).contentShape(Rectangle())
                }
                .buttonStyle(.plain)
                .accessibilityLabel(say("소리 크게 보기"))
            }
            if deck.length > 0 { DeckSlider(deck: deck) }
        }
        .padding(.horizontal, 14)
        .padding(.vertical, 12)
        .background(Tone.well, in: shape)
        .overlay { shape.strokeBorder(CardInk.line, lineWidth: 1).allowsHitTesting(false) }
        .onChange(of: plop.media.speaker.now) { _, now in deck.yield(to: now) }
        .onDisappear { deck.stop() }
    }

    private var state: some View {
        HStack(spacing: 6) {
            Text(verbatim: show.ending ?? "AUDIO").font(.system(size: 10.5, weight: .semibold, design: .monospaced))
            if deck.isLost {
                Text(say("재생하지 못했어요")).type(.tag, .regular)
            } else if deck.length > 0 {
                Text(verbatim: "\(Deck.clock(deck.at)) / \(Deck.clock(deck.length))").type(12, .regular).monospacedDigit()
            }
        }
    }

    private var key: some View {
        Button {
            thud()
            Task {
                await deck.load(media, from: plop.media)
                deck.toggle()
            }
        } label: {
            Circle().fill(Tone.strong).frame(width: 40, height: 40).overlay {
                if deck.isLoading {
                    ProgressView().tint(Tone.inverse).scaleEffect(0.75)
                } else {
                    Image(systemName: deck.isPlaying ? "pause.fill" : "play.fill").font(.system(size: 14, weight: .semibold))
                        .foregroundStyle(Tone.inverse).offset(x: deck.isPlaying ? 0 : 1)
                }
            }
        }
        .buttonStyle(DimStyle())
        .disabled(deck.isLoading)
        .accessibilityLabel(deck.isPlaying ? say("일시정지") : say("소리 재생"))
    }
}

nonisolated extension Show {
    /// 이름 끝의 갈래("MP4"). 이름이 없으면 주소에서 본다.
    var ending: String? {
        let from = name ?? media?.path.split(separator: "?").first.map(String.init) ?? ""
        let parts = from.split(separator: "/").last?.split(separator: ".") ?? []
        guard parts.count > 1, let tail = parts.last, (1...8).contains(tail.count), tail.allSatisfy(\.isASCII) else { return nil }
        return tail.uppercased()
    }
}
