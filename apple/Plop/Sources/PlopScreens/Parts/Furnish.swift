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
    @Environment(\.go) private var go
    @Environment(\.openURL) private var open

    init(plop: Plop) {
        self.plop = plop
        let loader = plop.media
        _photos = State(initialValue: Photos { address in
            guard let media = Media(address) else { return nil }
            return try? await loader.data(media)
        })
    }

    func body(content: Content) -> some View {
        content
            .words(of: plop)
            .groundwork()
            .tasted()
            .textLook(.plop)
            .textActs(acts)
            .environment(\.photos, photos)
            .environment(plop)
    }

    private var acts: Acts {
        let photos = photos
        return Acts(
            open: { if let place = Place($0) { go(place) } else { open($0) } },
            opens: { [Place.scheme, "http", "https", "mailto", "tel"].contains($0.scheme?.lowercased() ?? "") },
            picture: { source, size in await photos.image(source, pixels: Int(max(size.width, size.height))) }
        )
    }
}

public extension Look {
    /// 결과 글이 앱의 다른 글과 같은 색과 크기를 쓴다.
    static let plop = Look(
        ink: Tone.strong, text: Tone.text, soft: Tone.muted, faint: Tone.faint, line: Tone.line, fill: Tone.fill, paper: Tone.page,
        body: TypeStep.body.size, radius: Round.medium
    )
}
