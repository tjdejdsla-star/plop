#if DEBUG
import SwiftUI

/// 모든 부품을 모든 상태로 보여 주는 화면. 사진을 찍어 살피는 데만 쓴다.
public struct Gallery: View {
    public enum Page: String, CaseIterable, Identifiable {
        case tones, type, icons, buttons, marks, list, settings, inputs, menu, waiting, talk, long, split
        public var id: String { rawValue }
    }

    private let page: Page

    public init(_ page: Page) { self.page = page }
    /// 모르는 이름이면 색부터.
    public init(name: String) { page = Page(rawValue: name) ?? .tones }

    public var body: some View {
        Group {
            switch page {
            case .tones: TonesPage()
            case .type: TypePage()
            case .icons: IconsPage()
            case .buttons: ButtonsPage()
            case .marks: MarksPage()
            case .list: ListPage()
            case .settings: SettingsPage()
            case .inputs: InputsPage()
            case .menu: MenuPage()
            case .waiting: WaitingPage()
            case .talk: TalkPage()
            case .long: LongPage()
            case .split: SplitPage()
            }
        }
        .frame(maxWidth: .infinity, maxHeight: .infinity, alignment: .top)
        .background(Tone.page, ignoresSafeAreaEdges: .all)
        .groundwork()
    }
}

/// 갤러리의 한 쪽. 너비를 읽기 좋게 묶고 구른다.
struct Sheet<Content: View>: View {
    var width: CGFloat = Extent.reading
    @ViewBuilder let content: Content

    var body: some View {
        ScrollView {
            VStack(alignment: .leading, spacing: Space.group) { content }
                .frame(maxWidth: width, alignment: .leading)
                .padding(.horizontal, Space.side)
                .padding(.vertical, Space.wide)
                .frame(maxWidth: .infinity)
        }
        .livelyScroll()
    }
}

/// 이름표를 단 묶음.
struct Sample<Content: View>: View {
    let title: String
    @ViewBuilder let content: Content

    init(_ title: String, @ViewBuilder content: () -> Content) {
        self.title = title
        self.content = content()
    }

    var body: some View {
        VStack(alignment: .leading, spacing: 10) {
            SectionHead(title)
            content
        }
    }
}

private struct TonesPage: View {
    private let texts: [(String, Color)] = [
        ("또렷한 글", Tone.strong), ("읽는 글", Tone.text), ("고르지 않은 메뉴", Tone.muted), ("둘째 줄과 시각", Tone.faint),
        ("옅은 표시", Tone.trace),
    ]
    private let plates: [(String, Color)] = [
        ("page", Tone.page), ("desk", Tone.desk), ("side", Tone.side), ("card", Tone.card), ("fill", Tone.fill), ("deep", Tone.deep),
        ("hover", Tone.hover), ("chosen", Tone.chosen), ("line", Tone.line), ("edge", Tone.edge),
    ]

    var body: some View {
        Sheet {
            Sample("글의 단계") {
                Card {
                    VStack(alignment: .leading, spacing: 10) {
                        ForEach(texts, id: \.0) { Text($0.0).type(.body).foregroundStyle($0.1) }
                    }
                }
            }
            Sample("판") {
                LazyVGrid(columns: [GridItem(.adaptive(minimum: 104), spacing: 10)], spacing: 10) {
                    ForEach(plates, id: \.0) { name, tone in
                        VStack(spacing: 6) {
                            Bubble().fill(tone).overlay { Bubble().strokeBorder(Tone.line) }.frame(height: 56)
                            Text(name).type(.tag, .regular).foregroundStyle(Tone.faint)
                        }
                    }
                }
            }
            Sample("허락된 색") {
                HStack(spacing: 20) {
                    Mark.turn
                    Badge(3, turn: true)
                    Text("초대장 문구 정리").type(.row, .medium).foregroundStyle(Tone.thread)
                    ForEach(Engine.allCases, id: \.self) { EngineDot($0, side: 10) }
                }
            }
            Sample("둥글기") {
                HStack(alignment: .bottom, spacing: 12) {
                    ForEach([40, 64, 96] as [CGFloat], id: \.self) { side in
                        Bubble().fill(Tone.fill).frame(width: side * 1.6, height: side)
                    }
                }
            }
        }
    }
}

private struct TypePage: View {
    var body: some View {
        Sheet {
            ForEach(TypeStep.allCases, id: \.self) { step in
                VStack(alignment: .leading, spacing: 4) {
                    Text("\(String(describing: step)) \(Int(step.size))").type(.tag, .regular).foregroundStyle(Tone.faint)
                    Text(words(step)).type(step).foregroundStyle(Tone.strong)
                }
            }
            VStack(alignment: .leading, spacing: 4) {
                Text("body 여러 줄").type(.tag, .regular).foregroundStyle(Tone.faint)
                Text(Words.paragraph).type(.body).foregroundStyle(Tone.text)
            }
        }
    }

    private func words(_ step: TypeStep) -> String {
        switch step {
        case .number: "1,284"
        case .big: "무엇을 맡길까요"
        case .title: "작은 전시회"
        case .tag: "오후 2:10  프로젝트 3"
        default: "초대장 문구를 다듬고 있어요 Draft 12"
        }
    }
}

private struct IconsPage: View {
    var body: some View {
        Sheet(width: 860) {
            Sample("고르지 않은 것과 고른 것") {
                HStack(spacing: 26) {
                    ForEach([Icon.plop, .memo, .project, .work, .talk, .settings], id: \.self) { icon in
                        VStack(spacing: 16) {
                            Glyph(icon, 20, .medium).foregroundStyle(Tone.muted).frame(width: 30, height: 30)
                            Glyph(icon, 20, .medium, filled: true).foregroundStyle(Tone.strong).frame(width: 30, height: 30)
                        }
                    }
                }
            }
            Sample("모두") {
                LazyVGrid(columns: [GridItem(.adaptive(minimum: pick(72, 62)), spacing: 6)], spacing: 12) {
                    ForEach(Icon.allCases, id: \.self) { icon in
                        VStack(spacing: 5) {
                            Glyph(icon, 18).foregroundStyle(Tone.text).frame(width: 30, height: 26)
                            Text(String(describing: icon)).type(.tag, .regular).foregroundStyle(Tone.faint).lineLimit(1)
                        }
                    }
                }
            }
        }
    }
}

/// 지어낸 보기 글.
enum Words {
    static let paragraph = """
        전시장은 작은 방 두 칸이라 큰 그림은 안쪽 벽에 두는 것이 좋아요. 입구에는 소개 글과 함께 손바닥만 한 그림 세 점을 걸고, \
        관람 순서를 바닥의 선으로 알려 주면 안내문을 줄일 수 있어요.
        """
    static let longKorean = "비 오는 날에도 젖지 않고 돌아볼 수 있는 실내 산책길과 늦은 저녁까지 여는 찻집을 함께 찾아 하루 일정으로 정리하기"
    static let longEnglish = "Compare the three printing houses for the exhibition booklet and summarise paper, colour accuracy and delivery"
}
#endif
