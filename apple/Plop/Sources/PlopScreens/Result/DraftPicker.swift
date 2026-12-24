import PlopData
import PlopDesign
import PlopStore
import SwiftUI

/// 시안 여럿을 넘겨 보며 하나를 고른다. 고르면 그것으로 이어서 한다.
struct DraftPicker: View {
    let drafts: Outcome.Drafts
    let job: Int
    @Environment(Plop.self) private var plop
    @Environment(\.go) private var go
    @State private var spot: String?
    @State private var note = ""
    @State private var asking = false

    var body: some View {
        VStack(alignment: .leading, spacing: Space.medium) {
            pages
            if drafts.items.count > 1 { names }
            if let item = current { about(item) }
            if drafts.isOpen { answer } else if let picked = drafts.items.first(where: { $0.id == drafts.picked }) {
                Hint(say("\(label(picked))을 골랐어요"), .check)
            }
        }
    }

    private var current: Outcome.Drafts.Item? { drafts.items.first { $0.id == spot } ?? drafts.items.first { $0.id == drafts.picked } ?? drafts.items.first }

    private var pages: some View {
        ScrollView(.horizontal) {
            LazyHStack(spacing: 0) {
                ForEach(drafts.items) { item in
                    Button { if let show = show(item) { go(.show(show)) } } label: { picture(item) }
                        .buttonStyle(DimStyle())
                        .containerRelativeFrame(.horizontal)
                }
            }
            .scrollTargetLayout()
        }
        .scrollTargetBehavior(.paging)
        .scrollPosition(id: Binding { current?.id } set: { spot = $0 ?? spot })
        .scrollIndicators(.never)
        .frame(height: 300)
        .background(Tone.fill, in: RoundedRectangle(cornerRadius: Round.large, style: .continuous))
        .clipShape(RoundedRectangle(cornerRadius: Round.large, style: .continuous))
        .onKeyPress(.rightArrow) { step(1) }
        .onKeyPress(.leftArrow) { step(-1) }
    }

    private func show(_ item: Outcome.Drafts.Item) -> Show? {
        guard let media = item.media ?? item.thumb else { return nil }
        var show = Show(kind(item), media, name: item.name)
        show.thumb = item.thumb
        return show
    }

    @ViewBuilder private func picture(_ item: Outcome.Drafts.Item) -> some View {
        if let address = show(item).flatMap({ Poster.address($0, wide: false) }) {
            Photo(address, height: 300, fit: .fit, radius: 0, words: item.name)
        } else {
            VStack(spacing: Space.small) {
                Glyph(kind(item).icon, 26, .light).foregroundStyle(Tone.trace)
                Text(item.name).type(.row, .medium).foregroundStyle(Tone.text)
            }
            .frame(maxWidth: .infinity, maxHeight: .infinity)
            .contentShape(Rectangle())
        }
    }

    private func kind(_ item: Outcome.Drafts.Item) -> Show.Kind {
        guard let media = item.media else { return .image }
        let kind = Show.Kind(name: media.path.split(separator: "?").first.map(String.init) ?? "")
        // 주소에 끝이 없으면 그림이 있는 화면으로 본다
        return kind == .file ? .page : kind
    }

    private var names: some View {
        Chooser(Binding { current?.id ?? "" } set: { id in withAnimation(Move.small) { spot = id } }, drafts.items.map { Choice($0.id, label($0)) }, .track, wide: true)
    }

    private func about(_ item: Outcome.Drafts.Item) -> some View {
        VStack(alignment: .leading, spacing: 2) {
            if item.name != item.id { Text(item.name).type(.row, .semibold).foregroundStyle(Tone.strong) }
            if let about = item.about { Text(about).type(.sub).foregroundStyle(Tone.muted) }
        }
    }

    @ViewBuilder private var answer: some View {
        Field($note, say("덧붙일 말이 있으면 적어 주세요"))
        if asking {
            Confirm(say("지금 시안은 두고 새로 만들어요. 시간이 조금 걸려요"), yes: say("다시 만들기")) {
                asking = false
                plop.moreDrafts(of: job, note: words)
            } no: {
                asking = false
            }
        } else if let item = current {
            ActRow(items: [
                .init(id: "again", label: say("다시 만들기"), role: .side) { asking = true },
                .init(id: "pick", label: say("\(label(item))으로 이어서"), role: .main) {
                    if Press.take() { plop.pick(draft: item.id, of: job, note: words) }
                },
            ])
        }
    }

    private var words: String? { note.isEmpty ? nil : note }

    /// "a" 는 "A안". 이름이 따로 있는 시안은 그 이름.
    private func label(_ item: Outcome.Drafts.Item) -> String { item.id.count == 1 ? say("\(item.id.uppercased())안") : item.name }

    private func step(_ by: Int) -> KeyPress.Result {
        guard let i = drafts.items.firstIndex(where: { $0.id == current?.id }), drafts.items.indices.contains(i + by) else { return .ignored }
        withAnimation(Move.small) { spot = drafts.items[i + by].id }
        return .handled
    }
}
