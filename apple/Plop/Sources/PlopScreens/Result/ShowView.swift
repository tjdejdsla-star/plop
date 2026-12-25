import PlopData
import PlopDesign
import PlopStore
import PlopText
import SwiftUI

/// 결과물 하나를 크게: 그림, 영상, 소리, PDF, 웹 화면, 글.
public struct ShowView: View {
    let first: Show
    @Environment(Plop.self) var plop
    /// 넘겨 본 그림. 없으면 처음 연 것.
    @State var turned: Show?
    @State var links = false
    @State var isPointing = false
    @State var isFinding = false
    @State private var isWide = false
    /// 그림만 남기고 막대를 감췄는지. 그림을 한 번 톡 하면 바뀐다.
    @State private var isBare = false
    @Environment(\.colorScheme) private var scheme

    public init(_ show: Show) {
        first = show
    }

    var show: Show { turned ?? first }

    #if os(macOS)
    /// 살펴보기 칸에서 고른 화면 크기.
    @State var device = ShowDevice.phone
    /// 살펴보기 칸의 너비.
    @State var wide: CGFloat = 0
    /// 고른 크기를 칸에 맞추느라 줄인 만큼.
    @State var fit: CGFloat = 1
    @State var isComparing = false
    @Environment(\.leafFoot) var leafFoot
    @Environment(\.jot) var jot
    #endif

    public var body: some View {
        #if os(macOS)
        if let leafFoot { beside(leafFoot) } else { whole }
        #else
        whole
        #endif
    }

    @ViewBuilder private var whole: some View {
        let origin = plop.origin(of: first)
        // 그림은 검은 바탕에 화면 가득 놓고, 막대는 그 위에 뜬다
        let isDark = show.kind == .image && !isMac
        Leaf(show.title, .view(isShown: !isBare || !isDark), kicker: show.about(isWide: isWide), width: .infinity) {
            stage(origin, margin: isDark ? 0 : Space.large)
                .frame(maxWidth: .infinity, maxHeight: .infinity)
                .ignoresSafeArea(edges: isDark ? .all : [])
                .bottomBar(on: isDark ? .clear : nil) {
                    VStack(spacing: 0) {
                        foot(origin)
                        if isWeb, !isMac { widths }
                    }
                }
        } tail: {
            if isWeb, isMac {
                BarButton(isWide ? .fit : .desktop, isWide ? say("창 너비에 맞춤") : say("데스크톱 너비로 보기")) { isWide.toggle() }
            }
            BarButton(.share, say("저장하거나 보내기")) { Task { await Sender.send(show, plop) } }
            let groups = menu(origin)
            if !groups.isEmpty { BarMenu(.dots, say("더 보기")) { groups } }
        }
        .environment(\.ground, isDark ? .black : Tone.page)
        .environment(\.colorScheme, isDark ? .dark : scheme)
        #if os(iOS)
        .statusBarHidden(isDark && isBare)
        #endif
    }

    var isWeb: Bool { show.kind == .page && show.media?.isWriting == false }

    /// 넓은 화면용으로 그린 쪽을 폰 너비에 맞춰 볼지, 넓은 채로 줄여 볼지.
    private var widths: some View {
        VStack(spacing: 6) {
            Hairline()
            HStack(spacing: 2) {
                ForEach([false, true], id: \.self) { wide in
                    Button { withAnimation(Move.small) { isWide = wide } } label: {
                        Text(wide ? say("데스크톱") : say("화면에 맞춤")).type(.sub, .semibold)
                            .foregroundStyle(isWide == wide ? Tone.inverse : Tone.strong)
                            .padding(.horizontal, 16)
                            .frame(minHeight: 44)
                            .background { if isWide == wide { Capsule().fill(Tone.strong) } }
                            .contentShape(Capsule())
                    }
                    .buttonStyle(.plain)
                    .accessibilityAddTraits(isWide == wide ? .isSelected : [])
                }
            }
            .padding(4)
            .glass(Capsule())
            .feel(isWide)
            .padding(.bottom, 6)
        }
    }

    // MARK: 가운데

    @ViewBuilder func stage(_ origin: Outcome?, margin: CGFloat = Space.large) -> some View {
        switch show.kind {
        case .image, .pair:
            PictureStage(
                shows: album(origin), turned: $turned, first: first, isPointing: isPointing, margin: margin, isBare: $isBare
            ) { spot in point(at: spot, origin) }
        case .video: if let media = show.media { FilmStage(media: media) } else { nothing }
        case .audio: if let media = show.media { SoundStage(media: media, name: show.title, ending: show.ending) } else { nothing }
        case .pdf: if let media = show.media { PaperStage(media: media) } else { nothing }
        case .doc, .file: if let media = show.media { TextStage(media: media, name: show.name, title: origin?.title, source: loose, isFinding: $isFinding) } else { nothing }
        case .page: if let media = show.media { page(media, origin) } else { nothing }
        }
    }

    /// 본체가 글을 웹 화면으로 감싸 준 것은 글로 읽는다. 찾기와 글자 크기가 함께 온다.
    @ViewBuilder private func page(_ media: Media, _ origin: Outcome?) -> some View {
        if media.isWriting { TextStage(media: media, title: origin?.title, source: loose, isFinding: $isFinding) } else { WebStage(media: media, isWide: isWide) }
    }

    /// 살펴보기 칸에는 위 막대가 없어 글 끝에서 파일을 연다.
    private var loose: Show? {
        #if os(macOS)
        leafFoot == nil ? nil : show
        #else
        nil
        #endif
    }

    /// 여기서 볼 수 없는 것. 무엇인지 말하고 다른 길을 준다.
    private var nothing: some View {
        Blank(show.title, show.kind.icon, sub: show.web == nil ? say("여기서는 볼 수 없는 파일이에요") : show.web?.host()) {
            GlassButton(show.web == nil ? say("다른 앱으로 보내기") : say("브라우저에서 열기"), nil, .main) {
                if let web = show.web { open(web) } else { Task { await Sender.send(show, plop) } }
            }
        }
    }

    @Environment(\.openURL) private var open

    /// 같은 결과의 그림들. 옆으로 넘겨 본다.
    func album(_ origin: Outcome?) -> [Show] {
        let all = (origin?.shows ?? []).filter { $0.kind == .image || $0.kind == .pair }
        return all.contains { $0.id == first.id } ? all : [first]
    }

    // MARK: 아래

    @ViewBuilder func foot(_ origin: Outcome?) -> some View {
        if links, let job = origin?.job ?? show.job {
            LinkCard(job: job) { links = false }.frame(maxWidth: Extent.reading).padding(Space.medium)
        } else if isPointing {
            Hint(say("고칠 곳을 눌러 주세요"), .info).frame(maxWidth: Extent.reading).padding(.horizontal, Space.side).padding(.bottom, Space.large)
        } else if let caption = show.caption {
            Text(caption).type(.sub).foregroundStyle(Tone.muted).frame(maxWidth: Extent.reading).padding(.bottom, Space.medium)
        }
    }

    // MARK: 단추

    /// points 는 고칠 곳 짚기까지 넣을지. 살펴보기 칸은 그 단추를 따로 둔다.
    func menu(_ origin: Outcome?, points: Bool = true) -> [[MenuItem]] {
        var own: [MenuItem] = []
        if points, show.kind == .image || show.kind == .pair, origin?.job ?? show.job != nil {
            own.append(MenuItem(say("고칠 곳 짚기"), .rename, chosen: isPointing) { isPointing.toggle() })
        }
        if show.kind == .doc || show.media?.isWriting == true { own.append(MenuItem(say("글에서 찾기"), .search) { isFinding = true }) }
        var out: [MenuItem] = []
        // 아이폰은 보내기 창에 "파일에 저장"과 "이미지 저장"이 함께 있다
        if isMac, show.media != nil || show.after != nil { out.append(MenuItem(say("저장"), .update) { Task { await Sender.save(show, plop) } }) }
        if origin?.job ?? show.job != nil { out.append(MenuItem(say("링크로 보내기"), .link) { links = true }) }
        return [own, out].filter { !$0.isEmpty }
    }

    @Environment(\.go) private var go

    /// 짚은 자리를 말로 바꿔 그 결과의 쓰는 칸에 넣는다. 무엇을 바꿀지는 사람이 이어 쓴다.
    private func point(at spot: UnitPoint, _ origin: Outcome?) {
        guard let job = origin?.job ?? show.job else { return }
        isPointing = false
        plop.pens[.job(job)].put(say("\(show.title)의 \(spot.words) 부분을 "))
        go(.result(job))
    }
}

nonisolated extension Show {
    /// 이름 아래의 작은 글: "그림 · JPG", "HTML · 화면에 맞춤".
    func about(isWide: Bool) -> String {
        if kind == .page, media?.isWriting == false { return "HTML · " + (isWide ? say("데스크톱") : say("화면에 맞춤")) }
        return [kind.short(name), ending].compactMap(\.self).joined(separator: " · ")
    }
}

nonisolated extension Show.Kind {
    /// 크게 볼 때의 이름.
    func short(_ name: String?) -> String {
        switch self {
        case .doc, .file: icon(name) == .table ? say("표") : self == .doc ? say("문서") : say("파일")
        case .page: say("화면")
        default: self.name
        }
    }
}

nonisolated extension Media {
    /// 본체가 글을 덩이로 나눠 주는 자리(`/done/3/doc`).
    var isWriting: Bool { (path.split(separator: "?").first ?? "").hasSuffix("/doc") }
    /// 같은 글을 웹 화면이 아니라 덩이로 받는 주소.
    var writing: Media { isWriting ? Media(path.split(separator: "?").first.map(String.init)) ?? self : self }
}

extension UnitPoint {
    /// "오른쪽 위(가로 82%, 세로 14%)". AI 가 자리를 알아들을 만큼만 적는다.
    var words: String {
        let across = x < 0.34 ? say("왼쪽") : x > 0.66 ? say("오른쪽") : say("가운데")
        let down = y < 0.34 ? say("위") : y > 0.66 ? say("아래") : say("가운데")
        let place = across == down ? across : "\(across) \(down)"
        return say("\(place)(가로 \(Int(x * 100))%, 세로 \(Int(y * 100))%)")
    }
}
