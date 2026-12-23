import PlopData
import PlopDesign
import SwiftUI

/// 결과물의 미리보기. 하나면 크게, 여럿이면 옆으로 넘긴다. 누르면 크게 본다.
struct ShowStrip: View {
    let shows: [Show]
    /// 둘레의 여백. 여럿일 때 그만큼 더 나가 카드나 화면의 끝까지 이어진다.
    var bleed: CGFloat = Space.large
    @Environment(\.go) private var go
    @State private var room: CGFloat = 0

    var body: some View {
        if shows.count == 1 {
            tile(shows[0], width: nil, height: height(shows[0])).onGeometryChange(for: CGFloat.self, of: \.size.width) { room = $0 }
        } else {
            ScrollView(.horizontal) {
                HStack(alignment: .top, spacing: Space.small) { ForEach(shows) { tile($0, width: 150, height: 112) } }
            }
            .scrollIndicators(.never)
            .contentMargins(.horizontal, bleed, for: .scrollContent)
            .padding(.horizontal, -bleed)
        }
    }

    /// 화면과 문서는 좁은 자리에서 양옆이 잘리면 읽을 수 없다. 높이를 너비에 맞춘다.
    private func height(_ show: Show) -> CGFloat {
        guard show.isPicture else { return 64 }
        return show.isSheet && room > 0 ? min(210, room * (isNarrow ? 0.746 : 0.35)) : 210
    }

    private var isNarrow: Bool { room > 0 && room < 440 }

    private func tile(_ show: Show, width: CGFloat?, height: CGFloat) -> some View {
        Button { go(.show(show)) } label: {
            ShowTile(show: show, width: width, height: height, isWide: width == nil && !isNarrow).contentShape(Rectangle())
        }
        .buttonStyle(DimStyle())
        .accessibilityLabel(show.title)
        .accessibilityHint(say("크게 봐요"))
    }
}

nonisolated extension Show {
    /// 눈으로 볼 그림이 있는가.
    var isPicture: Bool { kind == .pair || Poster.address(self, wide: true) != nil }
    var title: String { name ?? kind.name }
    /// 웹 화면과 문서. 그림과 달리 위에서부터 읽는다.
    var isSheet: Bool { kind == .page || kind == .pdf }
}

/// 작은 그림과 그 설명. 설명이 없으면 이름을 적는다.
private struct ShowTile: View {
    let show: Show
    let width: CGFloat?
    let height: CGFloat
    let isWide: Bool
    @State private var isLost = false

    var body: some View {
        VStack(alignment: .leading, spacing: Space.tight) {
            ShowFace(show: show, width: width, height: height, isWide: isWide, isLost: $isLost)
            // 그림이 없으면 이름은 이미 그 자리에 적혔다
            if let caption = show.caption ?? (show.isPicture && !isLost ? show.name : nil) {
                Text(caption).type(.sub).foregroundStyle(Tone.faint).lineLimit(2).multilineTextAlignment(.leading)
            }
        }
        .frame(width: width, alignment: .leading)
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
    private var rim: some View { shape.strokeBorder(Tone.line, lineWidth: 1).allowsHitTesting(false) }

    private func half(_ media: Media?, _ word: String) -> some View {
        ZStack(alignment: .topLeading) {
            if let media { Photo(media.path, height: height, radius: 0, words: word) } else { Tone.fill.frame(height: height) }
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
        .background(Tone.fill, in: shape)
    }
}
