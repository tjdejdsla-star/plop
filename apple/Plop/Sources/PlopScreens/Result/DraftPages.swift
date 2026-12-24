import PlopData
import PlopDesign
import PlopStore
import SwiftUI

/// 시안을 옆으로 넘겨 보는 칸.
struct DraftPages: View {
    let items: [Outcome.Drafts.Item]
    let desk: Drafting
    /// 웹 화면을 만질 수 있나. 작은 칸에서는 누르면 크게 열린다.
    let isLive: Bool
    let opened: (Outcome.Drafts.Item) -> Void

    var body: some View {
        ScrollView(.horizontal) {
            LazyHStack(spacing: 0) {
                ForEach(items) { item in
                    Group {
                        if isLive {
                            DraftFace(item: item, isLive: true)
                        } else {
                            Button { opened(item) } label: { DraftFace(item: item, isLive: false).contentShape(Rectangle()) }
                                .buttonStyle(.plain)
                                .accessibilityLabel(say("시안 미리 보기, 누르면 크게 봐요, 옆으로 밀면 다른 시안"))
                        }
                    }
                    .containerRelativeFrame([.horizontal, .vertical])
                    .id(item.id)
                }
            }
            .scrollTargetLayout()
        }
        .scrollTargetBehavior(.paging)
        .scrollPosition(id: Binding { desk.spot ?? items.first?.id } set: { if let new = $0 { desk.spot = new } })
        .scrollIndicators(.never)
        .background(.white)
        .focusable(items.count > 1)
        .focusEffectDisabled()
        .onKeyPress(.rightArrow) { step(1) }
        .onKeyPress(.leftArrow) { step(-1) }
        .feel(desk.spot)
    }

    private func step(_ by: Int) -> KeyPress.Result {
        guard let index = items.firstIndex(where: { $0.id == desk.spot ?? items.first?.id }), items.indices.contains(index + by) else { return .ignored }
        withAnimation(Move.small) { desk.spot = items[index + by].id }
        return .handled
    }
}

/// 시안 하나의 모습. 흰 바탕에 전체가 다 들어오게 놓는다.
private struct DraftFace: View {
    let item: Outcome.Drafts.Item
    let isLive: Bool

    var body: some View {
        ZStack {
            Color.white
            if let media = item.media, item.kind == .page {
                WebStage(media: media, isWide: !isLive).allowsHitTesting(isLive)
            } else if let media = item.kind == .image ? item.media ?? item.thumb : item.thumb {
                GeometryReader { space in Photo(media.path, width: space.size.width, height: space.size.height, fit: .fit, radius: 0, words: item.name) }
            } else {
                VStack(spacing: 8) {
                    Glyph(item.kind.icon, 26, .light)
                    Text(item.name).type(14)
                }
                .foregroundStyle(.gray)
            }
        }
    }
}

/// 시안의 이름들. 고른 이름 아래에 선이 옮겨 간다.
struct DraftTabs: View {
    let items: [Outcome.Drafts.Item]
    let now: String?
    let picked: (String) -> Void
    @Namespace private var line

    var body: some View {
        if items.count > 1 {
            ViewThatFits(in: .horizontal) {
                row
                ScrollView(.horizontal) { row }.scrollIndicators(.never)
            }
            .padding(.leading, -8)
            .background(alignment: .bottom) { Tone.line.frame(height: 0.5) }
            .animation(Move.small, value: now)
        }
    }

    private var row: some View {
        HStack(spacing: 6) {
            ForEach(items) { item in
                let isOn = item.id == now
                Button { withAnimation(Move.small) { picked(item.id) } } label: {
                    // 굵기가 바뀌어도 옆 글이 밀리지 않게 자리는 늘 굵은 글의 너비로 잡는다
                    Text(item.label).tracking(-0.3).type(15, .semibold).hidden()
                        .overlay { Text(item.label).tracking(-0.3).type(15, isOn ? .semibold : .regular).foregroundStyle(isOn ? Tone.strong : Tone.faint).fixedSize() }
                        .lineLimit(1)
                        .fixedSize()
                        .frame(height: 44)
                        .overlay(alignment: .bottom) { if isOn { Capsule().fill(Tone.strong).frame(height: 2).matchedGeometryEffect(id: "line", in: line) } }
                        .padding(.horizontal, 8)
                        .contentShape(Rectangle())
                }
                .buttonStyle(.plain)
                .accessibilityAddTraits(isOn ? .isSelected : [])
            }
            Spacer(minLength: 0)
        }
    }
}

/// 시안 화면의 알약 단추.
struct DraftButton: View {
    private let title: String
    private let isMain: Bool
    private let isBig: Bool
    private let isWide: Bool
    private let action: () -> Void
    @Environment(\.isEnabled) private var isEnabled
    @Environment(\.thud) private var thud

    init(_ title: String, isMain: Bool = false, isBig: Bool = true, isWide: Bool = false, action: @escaping () -> Void) {
        self.title = title
        self.isMain = isMain
        self.isBig = isBig
        self.isWide = isWide
        self.action = action
    }

    var body: some View {
        Button { if Press.take() { thud(); action() } } label: {
            Text(title).type(isBig ? 14.5 : 13, .semibold).lineLimit(1)
                .foregroundStyle(isMain ? Tone.inverse : Tone.strong)
                .padding(.horizontal, isBig ? 22 : 16)
                .frame(maxWidth: isWide ? .infinity : nil, minHeight: isBig ? 48 : 40)
                .background(isMain ? Tone.strong : Tone.fill, in: Capsule())
                .contentShape(Capsule())
        }
        .buttonStyle(DimStyle())
        .opacity(isEnabled ? 1 : 0.5)
    }
}

extension Outcome.Drafts {
    func item(_ id: String?) -> Item? { items.first { $0.id == id } ?? items.first }
}

extension Outcome.Drafts.Item {
    var label: String { say("\(id)안") }
    /// "A안 · 책 더미와 달"
    var title: String { name == id ? label : "\(label) · \(name)" }
    /// 이름이 따로 있으면 낫표에 담아.
    var named: String { name == id ? "" : " 「\(name)」" }
    /// 이름을 모르는 파일은 웹 화면으로 본다.
    var kind: Show.Kind { file.map(Show.Kind.init(name:)) ?? .page }

    var show: Show? {
        guard let media = media ?? thumb else { return nil }
        var show = Show(kind, media, name: title)
        show.thumb = thumb
        return show
    }
}
