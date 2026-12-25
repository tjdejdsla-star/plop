import PlopData
import PlopDesign
import PlopStore
import PlopText
import SwiftUI

public extension View {
    /// 앱의 맨 바깥에 한 번. 화면들이 기대는 것을 모두 깐다: 가게, 바탕 글씨, 그림을 가져오는 길, 결과 글의 색, 방금 한 일 알림.
    /// 미리보기에서도 이것 하나면 된다: `#Preview { TurnsView().furnished(by: .sample) }`
    func furnished(by plop: Plop) -> some View {
        modifier(Furnished(plop: plop)).id(ObjectIdentifier(plop))
    }
}

private struct Furnished: ViewModifier {
    let plop: Plop
    @State private var photos: Photos
    @State private var link: URL?
    @Environment(\.go) private var go
    @Environment(\.openURL) private var open

    init(plop: Plop) {
        self.plop = plop
        let poster = Poster(plop.media)
        _photos = State(initialValue: Photos { await poster.bytes($0) })
    }

    func body(content: Content) -> some View {
        content
            .modifier(LinkAsk(link: $link))
            .words(of: plop)
            .sure(of: plop)
            .groundwork()
            .tasted()
            .textLook(.plop)
            .textActs(acts)
            .environment(\.photos, photos)
            .modifier(OwnSymbols(cards: plop.projects.cards))
            .environment(plop)
    }

    private static func isWeb(_ url: URL) -> Bool { ["http", "https"].contains(url.scheme?.lowercased() ?? "") }

    private var acts: Acts {
        let photos = photos
        return Acts(
            open: { url in
                if let place = Place(url) { return go(place) }
                if Self.isWeb(url) { open(url) } else { link = url }
            },
            opens: { $0.scheme.map { !["file", "data", "javascript", "about"].contains($0.lowercased()) } ?? false },
            picture: { source, size in await photos.image(source, pixels: Int(max(size.width, size.height))) }
        )
    }
}

/// 글 속의 링크 가운데 웹이 아닌 것은 다른 앱을 여니 어디로 가는지 보이고 묻는다. 물음 카드는 바탕 안에서만 부를 수 있다.
private struct LinkAsk: ViewModifier {
    @Binding var link: URL?
    @Environment(\.ask) private var ask
    @Environment(\.openURL) private var open

    func body(content: Content) -> some View {
        content.onChange(of: link) {
            guard let url = link else { return }
            link = nil
            ask(say("이 링크를 열까요?"), String(url.absoluteString.prefix(120)), yes: say("열기")) { open(url) }
        }
    }
}

/// 내가 정해 둔 프로젝트 그림을 깐다. 목록이 바뀔 때 화면 전체가 다시 그려지지 않게 따로 둔다.
private struct OwnSymbols: ViewModifier {
    let cards: Shelf<[Project]>

    func body(content: Content) -> some View {
        let own = (cards.value ?? []).compactMap { one in one.symbol.map { (one.name, $0) } }
        content.environment(\.projectSymbols, Dictionary(own) { first, _ in first })
    }
}

public extension Look {
    /// 답과 결과의 글이 앱의 다른 글과 같은 색과 크기를 쓴다.
    static let plop = Look(
        ink: Tone.text, text: Tone.text, soft: Tone.muted, faint: Tone.faint, line: pick(Tone.rule, Tone.line), fill: Tone.fill, paper: Tone.page,
        body: TypeStep.body.size, leading: pick(23 / 15, 25 / 16), radius: 12
    )

    /// 결과 화면의 카드 아래에 이어지는 문서.
    static let document: Look = {
        var look = Look.plop
        (look.body, look.leading) = (15.5, pick(25, 26) / 15.5)
        return look
    }()

    /// 온 화면으로 읽는 문서 한 편.
    static let sheet: Look = {
        var look = Look.document
        look.title = .init(22, .semibold)
        return look
    }()

    /// 접힌 과정 안의 "AI 가 남긴 말".
    static let said: Look = {
        var look = Look.plop
        (look.body, look.leading) = (15, pick(24, 25) / 15)
        return look
    }()

    #if os(macOS)
    /// 살펴보기 칸에서 읽는 글.
    static let paper: Look = {
        var look = Look.plop
        look.title = .init(20, .bold)
        look.width = 730
        look.isTight = true
        return look
    }()

    /// 맡긴 요청 창에 붙은 결과.
    static let small: Look = {
        var look = Look.plop
        (look.body, look.leading) = (14, 22 / 14)
        return look
    }()
    #endif
}
