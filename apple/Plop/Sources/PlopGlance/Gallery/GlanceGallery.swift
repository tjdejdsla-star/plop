#if DEBUG && os(iOS)
import PlopData
import PlopDesign
import PlopStore
import SwiftUI
import WidgetKit

/// 위젯과 실시간 현황, 공유 창을 한 화면에서 찍는 곳. 진짜 홈 화면에 놓지 않고도 모든 크기와 모습을 본다.
///
///     APP=… tools/shot.sh phone widgets/home widgets/large widgets/made widgets/lock widgets/quiet widgets/clear widgets/standby widgets/live widgets/share
public struct GlanceGallery: View {
    private let page: String
    @Environment(\.colorScheme) private var scheme

    public init(_ page: String) { self.page = page }

    public var body: some View {
        switch page {
        case "share": ShareSheet(Self.sharing(.line))
        case "share-memo": ShareSheet(Self.sharing(.memo))
        case "share-text": ShareSheet(Sharing(given: "", links: [], files: [], kind: .line, note: say("서른두 권을 한 표로 모았어요")))
        case "share-trouble": ShareSheet(Self.sharing(.line, trouble: say("영상은 하나에 70MB 까지예요")))
        default:
            VStack(spacing: 20) { shelf }
                .frame(maxWidth: .infinity, maxHeight: .infinity)
                .background { wall.ignoresSafeArea() }
        }
    }

    @ViewBuilder private var shelf: some View {
        switch page {
        case "large":
            tile(.large) { NowFace(kept: .sample, size: .large) }
            tile(.medium) { NowFace(kept: Self.stuck, size: .medium) }
            HStack(spacing: 24) {
                tile(.small) { NowFace(kept: Self.stuck, size: .small) }
                tile(.small) { TurnFace(kept: Self.many, size: .small) }
            }
        case "made":
            tile(.large) { MadeFace(kept: Self.pictured, size: .large, pictures: Self.album) }
            tile(.medium) { MadeFace(kept: .sample, size: .medium, pictures: Self.album) }
            tile(.medium) { MadeFace(kept: Self.pictured, size: .medium, pictures: Self.album) }
        case "lock": lock
        case "quiet": quiet
        case "clear": home.environment(\.widgetRenderingMode, .accented).environment(\.colorScheme, .dark)
        case "standby":
            HStack(spacing: 28) {
                NowFace(kept: .sample, size: .small).frame(width: 158, height: 158)
                TurnFace(kept: .sample, size: .small).frame(width: 158, height: 158)
            }
            .environment(\.colorScheme, .dark)
        case "live": live
        default: home
        }
    }

    private var isGlass: Bool { page == "clear" }

    @ViewBuilder private var wall: some View {
        switch page {
        case "standby": Color.black
        case "clear": LinearGradient(colors: [.gray, .black], startPoint: .topLeading, endPoint: .bottomTrailing)
        default: Color(white: scheme == .dark ? 0.22 : 0.62)
        }
    }

    // MARK: 홈 화면

    private var home: some View {
        VStack(spacing: 20) {
            HStack(spacing: 24) {
                tile(.small) { NowFace(kept: .sample, size: .small) }
                tile(.small) { TurnFace(kept: .sample, size: .small) }
            }
            tile(.medium) { NowFace(kept: .sample, size: .medium) }
            tile(.medium) { TurnFace(kept: .sample, size: .medium) }
            tile(.medium) { MadeFace(kept: Self.pictured, size: .medium, pictures: Self.album) }
        }
    }

    @ViewBuilder private var quiet: some View {
        HStack(spacing: 24) {
            tile(.small) { NowFace(kept: Kept(), size: .small) }
            tile(.small) { NowFace(kept: Kept(trouble: .alone), size: .small) }
        }
        HStack(spacing: 24) {
            tile(.small) { TurnFace(kept: Kept(), size: .small) }
            tile(.small) { NowFace(kept: Self.stale, size: .small) }
        }
        tile(.large) { NowFace(kept: Kept(), size: .large) }
        tile(.medium) { MadeFace(kept: Kept(), size: .medium) }
    }

    private var lock: some View {
        VStack(spacing: 28) {
            ForEach(Array([Kept.sample, Self.working, Kept(), Kept(trouble: .alone)].enumerated()), id: \.offset) { _, kept in
                LineFace(kept: kept)
                HStack(spacing: 16) {
                    RoundFace(kept: kept).frame(width: 72, height: 72).background(.white.opacity(0.16), in: Circle()).clipShape(Circle())
                    BarFace(kept: kept).frame(width: 160, height: 72)
                }
            }
        }
        .foregroundStyle(.white)
        .environment(\.colorScheme, .dark)
        .environment(\.widgetRenderingMode, .vibrant)
    }

    private enum Size {
        case small, medium, large
        var box: CGSize {
            switch self {
            case .small: CGSize(width: 170, height: 170)
            case .medium: CGSize(width: 364, height: 170)
            case .large: CGSize(width: 364, height: 382)
            }
        }
    }

    private func tile(_ size: Size, @ViewBuilder _ inside: () -> some View) -> some View {
        inside()
            .dynamicTypeSize(...DynamicTypeSize.accessibility1)
            .padding(16)
            .frame(width: size.box.width, height: size.box.height)
            .background { if isGlass { Color.white.opacity(0.12) } else { Plate() } }
            .clipShape(.rect(cornerRadius: 24, style: .continuous))
    }

    // MARK: 실시간 현황

    @ViewBuilder private var live: some View {
        if let one = DoingState(Self.working.glance), let asks = DoingState(Kept.sample.glance) {
            banner(one)
            banner(asks)
            banner(.over(after: one))
            banner(one, isStale: true)
            HStack(spacing: 40) {
                island(one)
                island(asks)
            }
        }
    }

    private func banner(_ state: DoingState, isStale: Bool = false) -> some View {
        DoingFace(state: state, isStale: isStale).frame(width: 370).background(.black.opacity(0.9), in: .rect(cornerRadius: 26, style: .continuous))
    }

    private func island(_ state: DoingState) -> some View {
        HStack(spacing: 60) {
            Glyph(.plop, 15)
            DoingMark(state: state, side: 8)
        }
        .foregroundStyle(.white).padding(.horizontal, 12).frame(height: 37).background(.black, in: Capsule())
    }

    // MARK: 지어낸 것

    private static var many: Kept {
        var kept = Kept.sample
        kept.glance.asks += [Glance.Ask(id: "mine:4", text: say("서른두 권을 한 표로 모았어요"), title: say("책 목록"), line: nil, ai: .gemini, isBlock: false, acts: [], check: 4, place: Spot.turns)]
        return kept
    }

    private static var working: Kept {
        var kept = Kept.sample
        kept.glance.asks = []
        kept.glance.works = Array(kept.glance.works.prefix(1))
        return kept
    }

    private static var stale: Kept {
        var kept = working
        kept.trouble = .away
        return kept
    }

    private static var stuck: Kept {
        var kept = Kept.sample
        kept.glance.stuck = kept.glance.works.removeFirst()
        return kept
    }

    private static let album = Pictures(in: .temporaryDirectory)

    private static var pictured: Kept {
        let picture = UIGraphicsImageRenderer(size: CGSize(width: 400, height: 300)).jpegData(withCompressionQuality: 0.8) { context in
            UIColor(white: 0.86, alpha: 1).setFill()
            context.fill(CGRect(x: 0, y: 0, width: 400, height: 300))
            for i in 0..<3 {
                UIColor(red: 0.95 - Double(i) * 0.18, green: 0.72, blue: 0.4 + Double(i) * 0.15, alpha: 1).setFill()
                context.cgContext.fillEllipse(in: CGRect(x: 40 + i * 110, y: 70 + i * 20, width: 100, height: 100))
            }
        }
        album.put(picture, at: "/sample/0")
        var kept = Kept.sample
        kept.glance.makes[0].picture = "/sample/0"
        return kept
    }

    private static func sharing(_ kind: Parcel.Kind, trouble: String? = nil) -> Sharing {
        let link = URL(string: "https://example.com/walk/winter")
        let photo = URL.temporaryDirectory.appending(path: "바다.jpg")
        try? Data(count: 1_240_000).write(to: photo)
        return Sharing(
            given: "", links: kind == .memo ? [link].compactMap(\.self) : [], files: kind == .memo ? [] : [FileOnDisk(name: "바다.jpg", type: "image/jpeg", url: photo)],
            kind: kind, trouble: trouble)
    }
}
#endif
