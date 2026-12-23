import PlopData
import PlopDesign
import PlopStore
import SwiftUI

/// 원본과 겹친 자리. 두 쪽이 저마다 무엇이라고 썼는지 위아래로 보이고, 어떻게 할지는 아래 단추가 정한다.
struct ClashView: View {
    let job: Int
    @Environment(Plop.self) private var plop

    var body: some View {
        let page = plop.work.page(job: job), overlap = plop.work.overlap(job: job)
        let isLanded = page.value?.finish?.lines.contains { $0.id.hasPrefix("merge") && $0.state == .landed } ?? false
        Leaf(say("겹친 자리"), kicker: page.value?.job.title, width: Extent.reading) {
            Loaded(overlap) { overlap in
                if overlap.files.isEmpty {
                    Blank(say("겹친 자리가 없어요"), .check, sub: isLanded ? say("이미 원본에 들어갔어요") : say("이대로 원본에 합칠 수 있어요"))
                } else {
                    Column(width: Extent.reading, gap: Space.wide) {
                        if let line = overlap.line { Text(line).type(.row).foregroundStyle(Tone.muted) }
                        ForEach(overlap.files) { ClashFile(file: $0) }
                    }
                }
            }
            .frame(maxWidth: .infinity, maxHeight: .infinity)
            .bottomBar { if let now = overlap.value, !now.files.isEmpty { acts(now) } }
        }
        .watching(page)
    }

    private func acts(_ overlap: Overlap) -> some View {
        var items = [ActRow.Item(id: "both", label: say("둘 다 살려 합치기"), role: .main) { if Press.take() { plop.mergeBoth(job: job) } }]
        // 원본에 저장하지 않은 바뀜은 어느 쪽으로도 덮지 않는다
        if !overlap.isUnsaved {
            items.append(.init(id: "job", label: say("이 일의 것으로"), role: .side) { if Press.take() { plop.resolve(job: job, keepsOrigin: false) } })
            items.append(.init(id: "origin", label: say("원본의 것으로"), role: .side) { if Press.take() { plop.resolve(job: job, keepsOrigin: true) } })
        }
        return ActRow(items: items)
            .frame(maxWidth: Extent.reading)
            .padding(.horizontal, Space.side)
            .padding(.vertical, Space.small)
    }
}

private struct ClashFile: View {
    let file: Overlap.File

    var body: some View {
        VStack(alignment: .leading, spacing: Space.medium) {
            Text(file.name).type(.row, .semibold).foregroundStyle(Tone.strong).accessibilityAddTraits(.isHeader)
            if file.spots.isEmpty { Hint(say("원본에서 이 파일을 저장하지 않고 고치는 중이에요")) }
            ForEach(file.spots.indices, id: \.self) { i in
                VStack(alignment: .leading, spacing: Space.small) {
                    Text(say("\(file.spots[i].line)번째 줄")).type(.tag).foregroundStyle(Tone.faint)
                    side(say("원본"), file.spots[i].origin)
                    side(say("이 일"), file.spots[i].job)
                }
            }
        }
        .frame(maxWidth: .infinity, alignment: .leading)
    }

    private func side(_ name: String, _ lines: [String]) -> some View {
        VStack(alignment: .leading, spacing: 4) {
            Text(name).type(.tag, .semibold).foregroundStyle(Tone.muted)
            if lines.isEmpty { Text(say("지웠어요")).type(.sub).foregroundStyle(Tone.faint) } else { CodeLines(lines) }
        }
        .padding(12)
        .frame(maxWidth: .infinity, alignment: .leading)
        .background(Tone.card, in: RoundedRectangle(cornerRadius: Round.medium, style: .continuous))
    }
}

/// 짧은 코드 몇 줄. 접지 않고 끝까지 보인다.
struct CodeLines: View {
    private let text: String

    init(_ lines: [String]) { text = lines.joined(separator: "\n") }

    var body: some View {
        Text(verbatim: text)
            .font(.system(.footnote, design: .monospaced))
            .foregroundStyle(Tone.text)
            .textSelection(.enabled)
            .fixedSize(horizontal: false, vertical: true)
    }
}
