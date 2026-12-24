import PlopData
import PlopDesign
import PlopStore
import PlopText
import SwiftUI

/// 물 말풍선 속의 답과 그 끝의 길. 한 줄 창과 메뉴 막대가 쓴다.
public struct HomeSay: View {
    private let talk: Talk?
    private let most: CGFloat
    @State private var scroll = HomeScroll()

    /// `most` 는 구르지 않고 자랄 수 있는 높이.
    public init(_ talk: Talk?, most: CGFloat) { (self.talk, self.most) = (talk, most) }

    public var body: some View {
        HomeAnswer(talk: talk, most: most, scroll: scroll) {
            if let talk { HStack(spacing: 5) { TalkRoads(talk: talk, place: talk.place, leads: false) }.type(.sub) }
        }
    }
}

/// 답이 제 자리에서 얼마나 차지하고, 넘치면 위아래로 더 있는지.
@Observable final class HomeScroll {
    struct Reach: Equatable { var above = false, below = false }

    var reach = Reach()
    /// 다 보이지 않아 안에서 구른다.
    fileprivate(set) var rolls = false
    /// 손이 닿아 있다.
    fileprivate(set) var isTouched = false
    /// 길게 눌러 메뉴가 떠 있다.
    fileprivate(set) var isHeld = false
    var spot = ScrollPosition()
    /// 글이 정말로 차지한 폭.
    fileprivate(set) var width: CGFloat?
    @ObservationIgnored fileprivate var y: CGFloat = 0
    @ObservationIgnored fileprivate var end: CGFloat = 0
    @ObservationIgnored fileprivate var page: CGFloat = 0

    fileprivate func note(_ geometry: ScrollGeometry) {
        y = max(0, geometry.contentOffset.y + geometry.contentInsets.top)
        page = geometry.containerSize.height
        end = max(0, geometry.contentSize.height - page)
        if rolls != (end > 1) { rolls = end > 1 }
        let now = Reach(above: y > 6, below: end - y > 24)
        if reach != now { reach = now }
    }

    /// 읽던 줄이 조금 남게 한 쪽을 내린다.
    func turn() { spot.scrollTo(y: min(end, y + max(page * 0.8, 120))) }
}

/// 물 말풍선 속의 글. 테두리와 그림자는 물이 그린다.
struct HomeAnswer<Tail: View>: View {
    let talk: Talk?
    let most: CGFloat
    @Bindable var scroll: HomeScroll
    let tail: Tail
    @State private var writing: Writing
    /// 쓰이는 중에 나온 답. 다 쓰인 뒤에도 같은 것을 써서 눈앞에서 다시 그려지지 않는다.
    @State private var live: Live?
    @Environment(Plop.self) private var plop

    init(talk: Talk?, most: CGFloat, scroll: HomeScroll, @ViewBuilder tail: () -> Tail) {
        self.talk = talk
        self.most = most
        self.scroll = scroll
        self.tail = tail()
        let words = talk?.told.words ?? ""
        _writing = State(initialValue: Writing(words))
        _live = State(initialValue: talk?.isDone == false ? Live(words) : nil)
    }

    var body: some View {
        ScrollView {
            held
                .onGeometryChange(for: CGFloat.self, of: \.size.width) { scroll.width = $0 }
                .frame(maxWidth: .infinity, alignment: .leading)
        }
        .scrollPosition($scroll.spot)
        .onScrollGeometryChange(for: ScrollGeometry.self, of: { $0 }) { scroll.note($1) }
        .onScrollPhaseChange { scroll.isTouched = $1 == .tracking || $1 == .interacting }
        .scrollDisabled(!scroll.rolls)
        .scrollIndicators(.hidden)
        .scrollBounceBehavior(.basedOnSize)
        .frame(maxHeight: most)
        .fixedSize(horizontal: false, vertical: true)
        .mask { HomeFade(reach: scroll.reach) }
        .accessibilityElement(children: .contain)
    }

    /// 길게 누르면 복사하거나 답장한다.
    @ViewBuilder private var held: some View {
        if let talk {
            TalkHold(talk: talk, plop: plop, isUp: { scroll.isHeld = $0 }) {
                words.padding(.horizontal, TalkSize.side).padding(.vertical, TalkSize.answer)
            }
        }
    }

    private var words: some View {
        let (text, notes) = talk?.told ?? ("", [])
        let shows = talk?.media ?? []
        return VStack(alignment: .leading, spacing: 10) {
            if !text.isEmpty || (notes.isEmpty && shows.isEmpty) {
                Group {
                    if let live { GrowingWords(live: live, text: text, isDone: talk?.isDone ?? true) } else { Snippet(writing) }
                }
                .textLook(.talk)
                .frame(minWidth: 36, alignment: .leading)
            }
            ForEach(notes, id: \.self) { MemoryRow(note: $0, plop: plop) }
            if !shows.isEmpty { Pictures(shows: shows, side: .leading) }
            tail
        }
    }
}

/// 더 있는 쪽의 글만 길게 옅어진다. 뚝 끊기면 잘린 것처럼 보인다.
private struct HomeFade: View {
    let reach: HomeScroll.Reach

    var body: some View {
        if reach == HomeScroll.Reach() { Rectangle() } else {
            VStack(spacing: 0) {
                LinearGradient(colors: [reach.above ? .clear : .black, .black], startPoint: .top, endPoint: .bottom).frame(height: 14)
                Rectangle()
                LinearGradient(colors: [.black, reach.below ? .clear : .black], startPoint: .top, endPoint: .bottom).frame(height: 56)
            }
        }
    }
}
