#if os(macOS)
import PlopData
import PlopDesign
import PlopText
import SwiftUI

/// 살펴보기 칸에서 그림도 파일도 없는 일. 옆 대화의 카드를 되풀이하지 않고 AI 가 남긴 글을 그대로 읽는다.
struct ResultPaper<Top: View>: View {
    let page: JobPage
    @ViewBuilder let top: Top
    @State private var isWide = false
    @Environment(\.go) private var go

    var body: some View {
        if let words = page.words {
            paper(words)
        } else {
            DeskEmpty(page.job.phase.isOver ? say("첨부 결과 없음") : say("결과 준비 중"), .text, say("작업 세부 내용")) { go(.job(page.job.id)) }
        }
    }

    private func paper(_ words: String) -> some View {
        ScrollView {
            VStack(alignment: .leading, spacing: 20) {
                top
                Text(page.job.title).type(20, .bold).foregroundStyle(Tone.strong).accessibilityAddTraits(.isHeader)
                Snippet(Writing(words)).textLook(.paper).padding(.top, TalkSize.bare)
            }
            .textSelection(.enabled)
            .frame(maxWidth: 730, alignment: .leading)
            .padding(isWide ? 44 : 28)
            .frame(maxWidth: .infinity)
        }
        .onGeometryChange(for: Bool.self) { $0.size.width > 480 } action: { isWide = $0 }
        .livelyScroll()
    }
}
#endif
