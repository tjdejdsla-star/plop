import PlopData
import PlopDesign
import SwiftUI

/// 결과물의 미리보기. 그림 하나는 통째로, 여럿은 두 칸으로 놓는다. 누르면 크게 본다.
struct ShowStrip: View {
    let shows: [Show]
    /// 이름이 있는 그림과 파일 아래에 내려받기 줄을 둔다. 파일의 줄이 따로 있는 결과 카드에는 두지 않는다.
    var saves = true
    @State private var room: CGFloat = 0

    var body: some View {
        VStack(alignment: .leading, spacing: 14) {
            ForEach(groups, id: \.first?.id) { group in
                if group.count > 1 { grid(group) } else if let show = group.first { ShowPiece(show: show, room: room, saves: saves) }
            }
        }
        .frame(maxWidth: .infinity, alignment: .leading)
        .onGeometryChange(for: CGFloat.self, of: \.size.width) { room = $0 }
    }

    /// 이어진 그림은 한 묶음이다.
    private var groups: [[Show]] {
        shows.prefix(8).reduce(into: []) { all, show in
            if show.kind == .image, all.last?.first?.kind == .image { all[all.count - 1].append(show) } else { all.append([show]) }
        }
    }

    private func grid(_ shows: [Show]) -> some View {
        let cell = GridItem(.flexible(minimum: 0), spacing: 10, alignment: .top)
        return LazyVGrid(columns: Array(repeating: cell, count: room >= 620 && shows.count > 2 ? 3 : 2), alignment: .leading, spacing: 14) {
            ForEach(shows) { ShowPiece(show: $0, room: room, saves: saves, isTile: true) }
        }
    }
}

nonisolated extension Show {
    /// 눈으로 볼 그림이 있는가.
    var isPicture: Bool { kind == .pair || Poster.address(self, wide: true) != nil }
    var title: String { name ?? kind.name }
    /// 웹 화면과 문서. 그림과 달리 위에서부터 읽는다.
    var isSheet: Bool { kind == .page || kind == .pdf }
}

/// 결과물 하나와 그 설명.
private struct ShowPiece: View {
    let show: Show
    let room: CGFloat
    let saves: Bool
    var isTile = false
    @Environment(\.go) private var go
    /// 본체에 그림이 없었다. 빈 네모를 두지 않고 이름만 적는다.
    @State private var isLost = false

    var body: some View {
        VStack(alignment: .leading, spacing: 7) {
            switch (show.kind, show.media) {
            case (.video, let media?): FilmInline(show: show, media: media, room: room)
            case (.audio, let media?): SoundInline(show: show, media: media)
            case (.doc, let media?): DocCard(show: show, media: media)
            case (.image, _) where isLost: again
            // 내려받기 줄이 곧 이 파일이다
            case (.file, _?) where keeps != nil: EmptyView()
            default:
                Button { go(.show(show)) } label: { face.contentShape(Rectangle()) }
                    .buttonStyle(DimStyle())
                    .accessibilityLabel(show.title)
                    .accessibilityHint(say("크게 봐요"))
            }
            if let media = keeps { SaveLine(show: show, media: media) }
            if let caption = show.caption, [.image, .video, .pair, .file].contains(show.kind), !isLost {
                Text(caption).tracking(pick(-0.1, -0.16)).lineSpacing(3).type(.sub).foregroundStyle(CardInk.soft).multilineTextAlignment(.leading)
            }
        }
    }

    /// 내려받을 것.
    private var keeps: Media? { saves && show.name != nil && [.image, .pdf, .file].contains(show.kind) ? show.media : nil }

    @ViewBuilder private var face: some View {
        let picture = Poster.address(show, wide: room > 440)
        switch show.kind {
        case .image where isTile: tile(picture ?? "")
        case .image: WholePhoto(picture ?? "", most: pick(380, 300), isFramed: isMac || keeps != nil, words: show.title) { isLost = true }
        case .page: page(picture)
        case .pair: pair
        case .pdf: line(.rich, show.caption ?? say("PDF 미리보기"), .next)
        default: line(show.kind.icon(show.name), show.title, .next)
        }
    }

    private var shape: RoundedRectangle { RoundedRectangle(cornerRadius: 18, style: .continuous) }
    private var rim: some View { shape.strokeBorder(CardInk.line, lineWidth: 1).allowsHitTesting(false) }

    private func tile(_ picture: String) -> some View {
        Tone.well
            .aspectRatio(1.22, contentMode: .fit)
            .overlay {
                GeometryReader { space in
                    Photo(picture, width: space.size.width, height: space.size.height, fit: .fit, radius: 0, words: show.title) { isLost = true }
                }
            }
            .clipShape(shape)
            .overlay { rim }
    }

    /// 웹 화면: 이름 줄 아래에 첫 모습.
    private func page(_ picture: String?) -> some View {
        VStack(alignment: .leading, spacing: 0) {
            HStack(spacing: 10) {
                Glyph(.page, pick(14, 16)).foregroundStyle(CardInk.soft)
                Text(show.caption ?? show.title).type(.value, .semibold).foregroundStyle(Tone.strong).lineLimit(2).multilineTextAlignment(.leading)
                Spacer(minLength: 0)
                Text(verbatim: "HTML").type(.tag, .medium).foregroundStyle(CardInk.soft)
                Glyph(.widen, 13, .medium).foregroundStyle(Tone.strong)
            }
            .padding(.horizontal, 14)
            .frame(minHeight: pick(46, 52))
            if let picture, !isLost {
                Hairline()
                Photo(picture, height: room > 0 ? min(pick(282, 208), room * 0.746) : 208, radius: 0, words: show.title, anchor: .top) { isLost = true }
            }
        }
        .background(Tone.card, in: shape)
        .clipShape(shape)
        .overlay { rim }
    }

    /// 바꾸기 전과 뒤를 나란히.
    private var pair: some View {
        VStack(alignment: .leading, spacing: 8) {
            if let name = show.name { Text(name).type(.value, .semibold).foregroundStyle(Tone.strong) }
            HStack(alignment: .top, spacing: 10) {
                if let before = show.before { half(before, say("전"), CardInk.mute) }
                if let after = show.after { half(after, show.before == nil ? say("새로 생긴 화면") : say("후"), Tone.strong) }
                if show.before == nil || show.after == nil { Color.clear.frame(maxWidth: .infinity, maxHeight: 1) }
            }
        }
    }

    private func half(_ media: Media, _ word: String, _ ink: Color) -> some View {
        VStack(alignment: .leading, spacing: 6) {
            Text(word).type(.tag, .semibold).foregroundStyle(ink)
            WholePhoto(media.path, most: 420, words: word)
        }
    }

    /// 그림을 받지 못했다. 누르면 다시 받는다.
    private var again: some View {
        Button { isLost = false } label: { line(.retry, say("사진 다시 불러오기"), nil).contentShape(shape) }.buttonStyle(DimStyle())
    }

    /// 그림 없이 이름만 있는 것.
    private func line(_ icon: Icon, _ words: String, _ tail: Icon?) -> some View {
        HStack(spacing: 10) {
            Glyph(icon, 15, .medium).foregroundStyle(CardInk.soft)
            Text(words).type(.value, .medium).foregroundStyle(Tone.strong).lineLimit(1).truncationMode(.middle)
            Spacer(minLength: 0)
            if let tail { Glyph(tail, 12, .semibold).foregroundStyle(CardInk.dim) }
        }
        .padding(.horizontal, 16)
        .frame(minHeight: 54)
        .background(Tone.card, in: shape)
        .overlay { rim }
    }
}

/// 결과물 하나의 작은 그림. 그림이 없으면 갈래와 이름.
struct ShowFace: View {
    let show: Show
    let width: CGFloat?
    let height: CGFloat
    let isWide: Bool
    /// 본체에 그림이 없었다. 빈 네모를 두지 않고 이름만 적는다.
    @Binding var isLost: Bool

    var body: some View {
        switch show.kind {
        case .pair:
            HStack(spacing: 2) {
                half(show.before, say("전"))
                half(show.after, say("후"))
            }
            .frame(width: width)
            .clipShape(shape)
            .overlay { rim }
        default:
            if !isLost, let picture = Poster.address(show, wide: isWide) {
                Photo(picture, width: width, height: height, words: show.title, anchor: show.isSheet ? .top : .center) { isLost = true }
                    .overlay { rim }
                    .overlay { if show.kind == .video { play } }
            } else {
                plain
            }
        }
    }

    private var shape: RoundedRectangle { RoundedRectangle(cornerRadius: Round.medium, style: .continuous) }
    /// 흰 그림이 흰 카드에 묻히지 않게.
    private var rim: some View { shape.strokeBorder(CardInk.line, lineWidth: 1).allowsHitTesting(false) }

    private func half(_ media: Media?, _ word: String) -> some View {
        ZStack(alignment: .topLeading) {
            if let media { Photo(media.path, height: height, radius: 0, words: word) } else { Tone.well.frame(height: height) }
            Text(word).type(.tag, .semibold).foregroundStyle(.white)
                .padding(.horizontal, 6).padding(.vertical, 2)
                .background(.black.opacity(0.55), in: Capsule())
                .padding(6)
        }
    }

    private var play: some View {
        Circle().fill(.black.opacity(0.5)).frame(width: 44, height: 44)
            .overlay { Image(systemName: "play.fill").font(.system(size: 16)).foregroundStyle(.white).offset(x: 1) }
            .accessibilityHidden(true)
    }

    private var plain: some View {
        HStack(spacing: Space.small + 2) {
            Glyph(show.kind.icon, 17).foregroundStyle(Tone.muted)
            Text(show.title).type(.sub, .medium).foregroundStyle(Tone.text).lineLimit(2).multilineTextAlignment(.leading)
            if width == nil { Spacer(minLength: 0) }
        }
        .padding(.horizontal, Space.medium + 2)
        .frame(maxWidth: width ?? .infinity, minHeight: width == nil ? 48 : height, alignment: .leading)
        .background(Tone.well, in: shape)
    }
}
