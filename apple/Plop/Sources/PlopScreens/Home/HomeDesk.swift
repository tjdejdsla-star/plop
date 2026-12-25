#if os(macOS)
import PlopData
import PlopDesign
import PlopStore
import PlopWater
import SwiftUI

/// Mac 의 첫 화면. 왼쪽 판은 물방울과 하는 중인 일과 쓰는 칸, 오른쪽 판은 내가 볼 것이다.
struct HomeDesk: View {
    let plop: Plop
    let water: WaterDirector

    var body: some View {
        GeometryReader { space in
            HStack(spacing: 7) {
                HomeStage(plop: plop, water: water).deskPane()
                if space.size.width >= 780 { HomeSide(plop: plop).deskPane().frame(width: space.size.width >= 1000 ? 344 : 300) }
            }
        }
    }
}

/// Mac 첫 화면의 왼쪽 판이 쓰는 크기. 낮은 창에서는 물방울과 줄이 한 단계씩 작아진다.
nonisolated struct HomeRoom: Equatable, Sendable {
    let size: CGSize
    /// 쓰는 칸이 차지하는 높이.
    let dock: CGFloat

    /// 제목 막대와 아래 줄까지 더한 창의 높이.
    private var window: CGFloat { size.height + 74 }
    var drop: CGFloat { window < 720 ? 164 : window < 780 ? 200 : 248 }
    var row: CGFloat { window < 720 ? 46 : window < 780 ? 50 : 56 }
    var above: CGFloat { min(84, max(10, (window - 700) * 0.28)) }
    /// 물방울과 줄이 놓이는 높이. 아주 높은 창에서는 더 늘리지 않고 쓰는 칸까지 가운데로 모은다.
    var inner: CGFloat { min(720, max(200, size.height - dock)) }
    var side: CGFloat { min(37, max(18, size.width * 0.05)) }
    var isWide: Bool { size.width >= 600 }
}

extension HomeFit {
    /// 답이 길면 물방울이 먼저 올라가고, 그래도 모자라면 작아진다. 줄 둘은 언제나 보인다.
    nonisolated init(_ room: HomeRoom, rows count: Int, answer: CGFloat) {
        let keep = CGFloat(min(2, count)) * room.row
        let lack = answer > 0 ? max(0, room.above + room.drop + 34 + answer + keep - room.inner) : 0
        let above = max(12, room.above - lack)
        // 물방울의 지름은 네모의 0.84 만큼이고, 위아래로 0.08 만큼씩 비운다
        let box = max(110, room.drop - max(0, lack - (room.above - above)))
        let top = above + box * 0.08, radius = box * 0.42
        let gap = box * 0.08 + (answer > 0 ? Self.over + answer + 14 : 50)
        self.init(
            top: top, radius: radius, gap: gap, rows: max(0, room.inner - top - radius * 2 - gap),
            answerMost: max(60, room.inner - 12 - 110 - 34 - keep))
    }
}

/// 물방울 아래의 줄들.
struct HomeDeskList: View {
    let plop: Plop
    let rows: HomeRows
    let room: HomeRoom
    @Environment(\.go) private var go

    var body: some View {
        ScrollView {
            VStack(spacing: 0) {
                ForEach(rows.shown) { HomeDeskRow(row: $0, room: room).offers(job: $0.job, plop).transition(.opacity) }
                if rows.more > 0 {
                    Button { go(.bench) } label: { Text(say("\(rows.more)개 더")).type(13).padding(.horizontal, 14).frame(height: 32) }
                        .buttonStyle(DeskStyle(radius: 10))
                }
            }
            .frame(maxWidth: 760)
            .padding(.horizontal, room.side)
            .frame(maxWidth: .infinity)
            .padding(.bottom, 8)
        }
        .scrollIndicators(.never)
        .scrollBounceBehavior(.basedOnSize)
    }
}

/// 하는 중인 일 하나: 작은 물방울, 이름과 지금 하는 것, 프로젝트, 맡은 AI, 상태.
private struct HomeDeskRow: View {
    let row: HomeRow
    let room: HomeRoom
    @Environment(\.go) private var go

    var body: some View {
        Button { go(.thread(row.id)) } label: {
            HomeDeskFace(row: row, room: room) { WaterSeat(row.id, radius: 11).frame(width: 32, height: 32) }
        }
        .buttonStyle(DeskStyle(radius: 14, ink: Tone.text))
        .seenThroughWater(row, as: HomeDeskFace(row: row, room: room) { Color.clear.frame(width: 32, height: 32) })
        .accessibilityHint(say("스레드를 열어요"))
        .heldMenu { row.job.map { job in [[MenuItem(say("자세히 보기"), .detail) { go(.job(job)) }]] } ?? [] }
    }
}

private struct HomeDeskFace<Drop: View>: View {
    let row: HomeRow
    let room: HomeRoom
    @ViewBuilder let drop: Drop

    var body: some View {
        HStack(spacing: 12) {
            drop
            VStack(alignment: .leading, spacing: 1) {
                Text(row.title).type(14, .medium).foregroundStyle(Tone.text).lineLimit(1)
                if let sub = row.sub { Text(sub).type(13).foregroundStyle(Tone.faint).lineLimit(1) }
            }
            .frame(maxWidth: .infinity, alignment: .leading)
            HStack(spacing: 12) {
                if room.isWide { Text(row.project ?? "").lineLimit(1).frame(width: 104, alignment: .leading) }
                DeskAgent(ai: row.ai).frame(width: 76, alignment: .leading)
                row.mark.frame(width: 16)
            }
            .type(13)
            .foregroundStyle(Tone.muted)
        }
        .padding(.leading, 8)
        .padding(.trailing, 12)
        .frame(height: room.row)
    }
}
#endif
