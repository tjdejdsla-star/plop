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
    @State private var links = false
    @State var isPointing = false
    @State var isFinding = false
    @State private var isWide = false

    public init(_ show: Show) {
        first = show
    }

    var show: Show { turned ?? first }

    #if os(macOS)
    /// 살펴보기 칸에서 고른 화면 크기.
    @State var device = ShowDevice.phone
    /// 살펴보기 칸의 너비.
    @State var wide: CGFloat = 0
    @Environment(\.leafFoot) var leafFoot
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
        Leaf(show.title, .side, kicker: origin?.title == show.title ? nil : origin?.title, width: .infinity) {
            stage(origin)
                .frame(maxWidth: .infinity, maxHeight: .infinity)
                .bottomBar { foot(origin) }
        } tail: {
            BarButton(.share, say("다른 앱으로 보내기")) { Task { await Sender.send(show, plop) } }
            let groups = menu(origin)
            if !groups.isEmpty { BarMenu(.dots, say("더 보기")) { groups } }
        }
    }

    // MARK: 가운데

    @ViewBuilder func stage(_ origin: Outcome?, margin: CGFloat = Space.large) -> some View {
        switch show.kind {
        case .image, .pair:
            PictureStage(shows: album(origin), turned: $turned, first: first, isPointing: isPointing, margin: margin) { spot in
                point(at: spot, origin)
            }
        case .video: if let media = show.media { FilmStage(media: media) } else { nothing }
        case .audio: if let media = show.media { SoundStage(media: media, name: show.title) } else { nothing }
        case .pdf: if let media = show.media { PaperStage(media: media) } else { nothing }
        case .doc: if let media = show.media { TextStage(media: media, title: origin?.title, isFinding: $isFinding) } else { nothing }
        case .page: if let media = show.media { page(media, origin) } else { nothing }
        case .file: nothing
        }
    }

    /// 본체가 글을 웹 화면으로 감싸 준 것은 글로 읽는다. 찾기와 글자 크기가 함께 온다.
    @ViewBuilder private func page(_ media: Media, _ origin: Outcome?) -> some View {
        if media.isWriting { TextStage(media: media, title: origin?.title, isFinding: $isFinding) } else { WebStage(media: media, isWide: isWide) }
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
    private func album(_ origin: Outcome?) -> [Show] {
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

    func menu(_ origin: Outcome?) -> [[MenuItem]] {
        var own: [MenuItem] = []
        if show.kind == .image || show.kind == .pair, origin?.job ?? show.job != nil {
            own.append(MenuItem(say("고칠 곳 짚기"), .rename, chosen: isPointing) { isPointing.toggle() })
        }
        if show.kind == .doc || show.media?.isWriting == true { own.append(MenuItem(say("글에서 찾기"), .search) { isFinding = true }) }
        if show.kind == .page, show.media?.isWriting == false {
            own.append(MenuItem(say("화면에 맞춤"), chosen: !isWide) { isWide = false })
            own.append(MenuItem(say("넓은 화면으로"), chosen: isWide) { isWide = true })
        }
        var out: [MenuItem] = []
        if show.media != nil || show.after != nil { out.append(MenuItem(say("저장"), .update) { Task { await Sender.save(show, plop) } }) }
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

extension Media {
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
