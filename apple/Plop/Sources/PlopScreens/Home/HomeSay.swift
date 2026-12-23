import PlopData
import PlopDesign
import PlopStore
import PlopText
import PlopWater
import SwiftUI

/// 물 말풍선 속의 답. 테두리와 그림자는 물이 그리므로 여기는 글만 놓는다.
public struct HomeSay: View {
    private let talk: Talk?
    private let most: CGFloat
    @State private var writing: Writing
    /// 쓰이는 중에 나온 답. 다 쓰인 뒤에도 같은 것을 써서 눈앞에서 다시 그려지지 않는다.
    @State private var live: Live?
    @Environment(\.go) private var go

    /// `most` 는 구르지 않고 자랄 수 있는 높이.
    public init(_ talk: Talk?, most: CGFloat) {
        self.talk = talk
        self.most = most
        _writing = State(initialValue: Writing(talk?.text ?? ""))
        _live = State(initialValue: talk?.isDone == false ? Live(talk?.text ?? "") : nil)
    }

    public var body: some View {
        ScrollView {
            VStack(alignment: .leading, spacing: Space.small) {
                Group {
                    if let live { GrowingWords(live: live, text: talk?.text ?? "", isDone: talk?.isDone ?? true) } else { Snippet(writing) }
                }
                .textLook(.talk)
                if let shows = talk?.media, !shows.isEmpty { Pictures(shows: shows, side: .leading) }
                if let talk { HomeTail(talk: talk) }
            }
            .padding(.horizontal, TalkSize.side)
            .padding(.vertical, TalkSize.words)
        }
        .scrollIndicators(.hidden)
        .scrollBounceBehavior(.basedOnSize)
        .frame(maxHeight: most)
        .fixedSize(horizontal: false, vertical: true)
        .accessibilityElement(children: .contain)
        .accessibilityHint(say("누르면 물방울이 삼켜요"))
    }
}

/// 답 아래의 작은 줄: 이어진 스레드나 메모로 가는 길.
struct HomeTail: View {
    let talk: Talk
    @Environment(\.go) private var go

    var body: some View {
        if let place = talk.place {
            link(place.title, .talk) { go(.thread(place.id)) }
        }
        ForEach(talk.links.indices, id: \.self) { i in
            switch talk.links[i] {
            case .memo(let id): link(say("메모 보기"), .memo) { go(.memo(id)) }
            case .thread(let id, let title): link(title ?? say("스레드 보기"), .talk) { go(.thread(id)) }
            case .addon(let plan): link(say("만들 기능의 계획 보기"), .puzzle) { go(.plan(String(plan))) }
            case .web(let url): Link(destination: url) { TailNote(url.host() ?? say("링크 열기"), .open) }
            case .jobs: EmptyView()
            }
        }
    }

    private func link(_ words: String, _ icon: Icon, _ action: @escaping () -> Void) -> some View {
        Button(action: action) { TailNote(words, icon, tone: Tone.muted).lineLimit(1) }.buttonStyle(.plain)
    }
}
