import PlopData
import PlopDesign
import PlopStore
import SwiftUI

/// 벽돌처럼 엇갈려 쌓은 칸들. 갈래마다 높이가 달라, 새것부터 그때 낮은 줄에 놓는다.
struct MadeWall: View {
    let items: [MadeItem]
    let names: Bool

    var body: some View {
        HStack(alignment: .top, spacing: 12) {
            ForEach(rows.indices, id: \.self) { at in
                LazyVStack(alignment: .leading, spacing: 20) { ForEach(rows[at]) { MadeTile(item: $0, names: names) } }
                    .frame(maxWidth: .infinity, alignment: .top)
            }
        }
    }

    private var rows: [[MadeItem]] {
        var rows = Array(repeating: [MadeItem](), count: pick(3, 2)), tall = Array(repeating: CGFloat(0), count: pick(3, 2))
        for item in items {
            let at = tall.indices.min { tall[$0] < tall[$1] } ?? 0
            rows[at].append(item)
            tall[at] += MadeTile.height(item.show) + 54
        }
        return rows
    }
}

/// 칸 하나: 첫 모습, 이름, 프로젝트와 때.
private struct MadeTile: View {
    let item: MadeItem
    let names: Bool
    @State private var isLost = false
    @Environment(\.go) private var go

    static func height(_ show: Show) -> CGFloat {
        switch show.kind {
        case .doc, .pdf: 210
        case .page: 190
        case .image, .pair, .video: 160
        case .file where show.isTable: 150
        case .audio, .file: 130
        }
    }

    var body: some View {
        Button { item.open(go) } label: {
            VStack(alignment: .leading, spacing: 10) {
                face
                    .frame(maxWidth: .infinity)
                    .frame(height: Self.height(item.show))
                    .background(pick(Tone.fill, Tone.card))
                    .clipShape(RoundedRectangle(cornerRadius: Round.large, style: .continuous))
                VStack(alignment: .leading, spacing: 3) {
                    Text(item.label).type(.value, .semibold).foregroundStyle(Tone.strong)
                    Text(item.under(names: names)).type(.sub).foregroundStyle(Tone.faint)
                }
                .lineLimit(1)
                .padding(.horizontal, 2)
            }
            .contentShape(Rectangle())
        }
        .buttonStyle(DimStyle())
        .accessibilityLabel("\(item.label), \(item.under(names: names))")
        .modifier(MadeMenu(item: item))
    }

    @ViewBuilder private var face: some View {
        let kind = item.show.kind
        if kind == .pair {
            ShowFace(show: item.show, width: nil, height: Self.height(item.show), isWide: false, isLost: $isLost)
        } else if kind != .doc, !isLost, let picture = Poster.address(item.show, wide: false) {
            Photo(picture, height: Self.height(item.show), radius: 0, words: item.label, anchor: item.show.isSheet ? .top : .center) { isLost = true }
        } else if kind == .doc || kind == .pdf || item.show.isTable {
            MadePaper(outcome: item.outcome)
        } else {
            Glyph(kind.icon, 24, .light).foregroundStyle(Tone.trace)
        }
    }
}

/// 종이 한 장처럼: 제목을 진하게, 그 아래 무엇을 했는지 옅게. 아래로 흐려진다.
private struct MadePaper: View {
    let outcome: Outcome

    var body: some View {
        let ground = pick(Tone.fill, Tone.card)
        VStack(alignment: .leading, spacing: 9) {
            Text(outcome.title).type(.sub, .semibold).foregroundStyle(Tone.strong).lineLimit(2)
            Text(outcome.summary ?? "").type(.tag, .regular).lineSpacing(pick(2, 4)).foregroundStyle(Tone.faint).lineLimit(9)
            Spacer(minLength: 0)
        }
        .multilineTextAlignment(.leading)
        .padding(16)
        .frame(maxWidth: .infinity, maxHeight: .infinity, alignment: .topLeading)
        .overlay(alignment: .bottom) { LinearGradient(colors: [ground.opacity(0), ground], startPoint: .top, endPoint: .bottom).frame(height: 44) }
    }
}

/// 줄로 볼 때.
struct MadeRow: View {
    let item: MadeItem
    let names: Bool
    @Environment(\.go) private var go
    @State private var isLost = false

    var body: some View {
        Row(item.outcome.title, sub: item.under(names: names), action: { item.open(go) }) {
            if item.show.isPicture, !isLost, let picture = Poster.address(item.show, wide: false) {
                Photo(picture, width: side, height: side, radius: 8) { isLost = true }
            } else {
                Glyph(item.show.kind.icon, 15).foregroundStyle(Tone.muted)
                    .frame(width: side, height: side)
                    .background(Tone.fill, in: RoundedRectangle(cornerRadius: 8, style: .continuous))
            }
        } tail: {
            EmptyView()
        }
        .modifier(MadeMenu(item: item))
    }

    private let side: CGFloat = pick(30, 40)
}

private extension MadeItem {
    /// 누르면 그 일의 결과로 간다. 일이 없는 것은 바로 크게 본다.
    func open(_ go: Go) { if let job = outcome.job { go(.result(job)) } else { go(.show(show)) } }

    /// 파일 이름의 이음표는 글자 사이의 빈칸으로 읽는다.
    var label: String { name.replacingOccurrences(of: "[-_]+", with: " ", options: .regularExpression) }

    func under(names: Bool) -> String {
        let when = outcome.at.map { Calendar.current.isDateInToday($0) ? Moment.clock($0) : "\(Moment.date($0)) \(Moment.clock($0))" }
        return [names ? outcome.project : nil, when].compactMap(\.self).joined(separator: " · ")
    }
}

private extension Show {
    var isTable: Bool { kind == .file && [".xlsx", ".xls", ".numbers"].contains { title.lowercased().hasSuffix($0) } }
}
