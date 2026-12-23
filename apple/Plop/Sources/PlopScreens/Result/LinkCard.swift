import PlopData
import PlopDesign
import PlopStore
import SwiftUI

/// 결과를 기한이 있는 링크로 보내기. 며칠 열어 둘지 고른 뒤에만 만든다.
struct LinkCard: View {
    let job: Int
    let close: () -> Void
    @Environment(Plop.self) private var plop
    @State private var days = 7
    @State private var links: [Share] = []
    @State private var isMaking = false

    var body: some View {
        Card {
            VStack(alignment: .leading, spacing: Space.medium) {
                HStack {
                    Text(say("링크로 보내기")).type(.row, .semibold).foregroundStyle(Tone.strong)
                    Spacer(minLength: 0)
                    Button(action: close) { Glyph(.close, 11, .semibold).foregroundStyle(Tone.faint).contentShape(Rectangle().inset(by: -14)) }
                        .buttonStyle(DimStyle()).accessibilityLabel(say("닫기"))
                }
                Hint(say("링크를 받은 사람은 누구나 이 결과를 볼 수 있어요. 고칠 수는 없고, 정한 날이 지나면 저절로 닫혀요"))
                Chooser($days, [Choice(1, say("하루")), Choice(7, say("일주일")), Choice(30, say("30일"))])
                ForEach(links) { row($0) }
                ActRow(items: [.init(id: "make", label: isMaking ? say("만드는 중") : say("링크 만들기"), role: .main, run: make)], size: .small)
                    .disabled(isMaking)
            }
        }
        .task { links = await plop.shares(of: job) }
        .transition(.opacity)
    }

    private func row(_ share: Share) -> some View {
        HStack(spacing: Space.medium) {
            VStack(alignment: .leading, spacing: 1) {
                Text(share.url.host() ?? "").type(.sub, .medium).foregroundStyle(Tone.text).lineLimit(1)
                if let until = share.until { Text(say("\(Moment.next(until))까지")).type(.sub).foregroundStyle(Tone.faint) }
            }
            Spacer(minLength: 0)
            WordButton(say("닫기"), step: .sub) {
                plop.stop(share)
                links.removeAll { $0.id == share.id }
            }
            WordButton(say("복사"), step: .sub) { copy(share) }
        }
    }

    private func make() {
        isMaking = true
        Task {
            if let share = await plop.share(job: job, days: days) {
                links.insert(share, at: 0)
                copy(share)
            }
            isMaking = false
        }
    }

    private func copy(_ share: Share) {
        Sender.copy(share.url.absoluteString)
        plop.mention(say("링크를 복사했어요"))
    }
}
