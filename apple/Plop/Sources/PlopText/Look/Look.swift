import SwiftUI

/// 글을 그리는 데 쓰는 색과 크기. 앱이 디자인 값으로 한 번 채워 건네고, 채우지 않으면 무채색 기본값을 쓴다.
///
///     Page(writing).textLook(Look(ink: Tone.ink, text: Tone.text, body: 15))
public nonisolated struct Look: Sendable, Equatable {
    /// 제목과 굵은 글
    public var ink: Color
    /// 본문
    public var text: Color
    /// 덧붙인 글, 인용
    public var soft: Color
    /// 꼬리표, 줄 번호, 목록의 점
    public var faint: Color
    /// 가는 줄
    public var line: Color
    /// 코드와 강조의 바탕
    public var fill: Color
    /// 글이 놓인 바탕. 넓은 표에서 첫 칸을 붙박을 때 뒤를 가린다.
    public var paper: Color
    /// 형광펜, 찾은 글
    public var mark: Color
    /// 더한 줄의 바탕과 그 가운데 달라진 낱말의 바탕
    public var added: Color
    public var addedWord: Color
    /// 뺀 줄의 바탕과 달라진 낱말의 바탕
    public var removed: Color
    public var removedWord: Color

    /// 글씨 이름. nil 이면 시스템 글씨.
    public var family: String?
    /// 본문 크기. 나머지는 모두 여기서 나온다.
    public var body: CGFloat
    /// 이어지는 글의 줄 높이(글자 크기의 몇 배). 목록의 줄은 이보다 1 좁다.
    public var leading: CGFloat
    /// 읽는 글의 가장 넓은 폭
    public var width: CGFloat
    /// 카드의 둥글기
    public var radius: CGFloat
    /// 문서의 이름으로 쓰는 가장 큰 제목. nil 이면 본문보다 조금 큰 보통 제목이다.
    public var title: Title?
    /// 말풍선처럼 덩이 사이를 아낀다.
    public var isTight = false

    public struct Title: Sendable, Equatable {
        let size: CGFloat
        let weight: Font.Weight

        public init(_ size: CGFloat, _ weight: Font.Weight) { (self.size, self.weight) = (size, weight) }
    }

    public init(
        ink: Color = .grey(0.07, 0.96), text: Color = .grey(0.19, 0.86), soft: Color = .grey(0.42, 0.62), faint: Color = .grey(0.6, 0.45),
        line: Color = .grey(0.89, 0.22), fill: Color = .grey(0.965, 0.145), paper: Color = .grey(1, 0.09), mark: Color = .grey(0.84, 0.36),
        added: Color = .grey(0.925, 0.2), addedWord: Color = .grey(0.81, 0.36), removed: Color = .grey(0.985, 0.115), removedWord: Color = .grey(0.925, 0.2),
        family: String? = nil, body: CGFloat = Native.bodySize, leading: CGFloat = 1.6, width: CGFloat = 760, radius: CGFloat = 14
    ) {
        self.ink = ink
        self.text = text
        self.soft = soft
        self.faint = faint
        self.line = line
        self.fill = fill
        self.paper = paper
        self.mark = mark
        self.added = added
        self.addedWord = addedWord
        self.removed = removed
        self.removedWord = removedWord
        self.family = family
        self.body = body
        self.leading = leading
        self.width = width
        self.radius = radius
    }

    static let plain = Look()

    /// 찾은 글의 바탕. 지금 보는 것은 더 짙게.
    func found(_ isCurrent: Bool) -> Color { isCurrent ? ink.opacity(0.34) : mark }
}

/// 글이 앱에 부탁하는 일. 모두 앱이 정한다: 어디서 열지, 그림을 어디서 가져올지.
public struct Acts {
    /// 링크를 눌렀다.
    public var open: (URL) -> Void
    /// 눌러도 되는 주소인가. 아니면 보통 글로 보인다.
    public var opens: (URL) -> Bool
    /// 그림을 보일 크기(픽셀)로 줄여 준다.
    public var picture: @Sendable (_ source: String, _ pixels: CGSize) async -> CGImage?
    /// 그림을 눌렀다. 없으면 누를 수 없다.
    public var enlarge: ((Block.Picture) -> Void)?
    /// 복사했다. 앱이 알림을 띄우고 싶을 때만.
    public var copied: () -> Void

    public init(
        open: @escaping (URL) -> Void = { _ in },
        opens: @escaping (URL) -> Bool = { ["http", "https", "mailto", "tel"].contains($0.scheme?.lowercased() ?? "") },
        picture: @escaping @Sendable (String, CGSize) async -> CGImage? = { _, _ in nil },
        enlarge: ((Block.Picture) -> Void)? = nil,
        copied: @escaping () -> Void = {}
    ) {
        self.open = open
        self.opens = opens
        self.picture = picture
        self.enlarge = enlarge
        self.copied = copied
    }

    fileprivate func url(_ link: String) -> URL? {
        guard let url = URL(string: link) ?? link.addingPercentEncoding(withAllowedCharacters: .urlFragmentAllowed).flatMap(URL.init(string:)), opens(url) else { return nil }
        return url
    }
}

/// 앱이 건넨 일을 담아 두는 자리. 앱이 그릴 때마다 새 클로저를 건네도 자리는 그대로라, 줄들이 다시 그려지지 않는다.
@dynamicMemberLookup final class Errands {
    var now: Acts

    /// 앱이 아무 일도 건네지 않았을 때
    static let none = Errands()

    init(_ now: Acts = Acts()) { self.now = now }

    subscript<T>(dynamicMember path: KeyPath<Acts, T>) -> T { now[keyPath: path] }

    func url(_ link: String) -> URL? { now.url(link) }
}

extension EnvironmentValues {
    /// 글의 색과 크기.
    @Entry public var textLook = Look.plain
    /// 글이 앱에 부탁하는 일.
    @Entry public var textActs = Acts()
    /// 글자 크기 설정까지 셈에 넣은 값. 화면 하나의 맨 위에서 한 번 정한다.
    @Entry var setting = Setting(.plain)
    /// 지금 밝기로 정해진 색. 글 상자와 판이 쓴다.
    @Entry var palette = Palette(.plain, in: EnvironmentValues())
    @Entry var errands = Errands.none
}

extension View {
    public func textLook(_ look: Look) -> some View { environment(\.textLook, look) }
    public func textActs(_ acts: Acts) -> some View { environment(\.textActs, acts) }

    /// 안의 모든 덩이가 함께 쓸 조판 값을 정한다. `flat` 이면 물방울 안: 굴리는 칸과 시스템 글 상자를 쓰지 않는다.
    func typeset(flat: Bool = false) -> some View { modifier(Typeset(flat: flat)) }
}

private struct Typeset: ViewModifier {
    let flat: Bool
    @Environment(\.self) private var all
    @State private var errands = Errands()

    func body(content: Content) -> some View {
        errands.now = all.textActs
        return content
            .environment(\.errands, errands)
            .environment(\.setting, Setting(all.textLook, size: all.dynamicTypeSize, flat: flat))
            .environment(\.palette, Palette(all.textLook, in: all))
    }
}
