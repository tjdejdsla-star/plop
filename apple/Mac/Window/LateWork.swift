import PlopData
import PlopDesign
import PlopScreens
import PlopStore
import SwiftUI

/// 대화 아래의 "최근 활동": 이 프로젝트에서 가장 늦게 움직인 스레드 몇 줄. 제목 막대의 단추로 여닫는다.
struct LateWork: View {
    static let key = "studio.late"
    /// 창이 이보다 낮으면 대화에 자리를 내준다.
    static let least: CGFloat = 808

    let studio: Studio
    let width: CGFloat
    let isLow: Bool
    @AppStorage(Self.key) private var isOn = false
    @State private var rows: [Bench] = []
    @Environment(Plop.self) private var plop
    @Environment(\.go) private var go

    var body: some View {
        VStack(alignment: .leading, spacing: 0) {
            HStack(spacing: 6) {
                Button { studio.over = .late } label: { Text(say("최근 활동")).type(12.5, .semibold).padding(.horizontal, 4).frame(height: 24) }
                    .buttonStyle(DeskStyle(radius: 6, ink: Tone.text))
                Button { terminal() } label: { Text(say("터미널")).padding(.horizontal, 4).frame(height: 24) }
                    .buttonStyle(DeskStyle(radius: 6))
                Spacer()
                DeskButton(.close, say("활동 접기"), size: 11, side: 24) { isOn = false }
            }
            .padding(.leading, -4)
            .frame(height: isLow ? 30 : 37)
            ForEach(rows) { row($0) }
        }
        .type(12.5)
        .padding(.horizontal, 21)
        .padding(.top, 4)
        .padding(.bottom, isLow ? 9 : 16)
        .background(Tone.side)
        .overlay(alignment: .top) { Rectangle().fill(Tone.line).frame(height: 1) }
        .onChange(of: Seen(rows: plop.threads.bench.value, main: studio.scene.main), initial: true) { rows = Array(studio.late(plop).prefix(isLow ? 2 : 3)) }
    }

    private struct Seen: Equatable {
        let rows: [Bench]?
        let main: Place?
    }

    /// 결과가 있으면 곁에 펴고, 없으면 그 스레드로.
    private func row(_ row: Bench) -> some View {
        Button { if let job = row.job { if !studio.look(at: .result(job), plop) { go(.result(job)) } } else { go(.thread(row.id)) } } label: {
            HStack(spacing: 11) {
                Text(row.updated.map(Moment.time) ?? "").monospacedDigit().foregroundStyle(Tone.faint)
                HStack(spacing: 6) {
                    ThreadDot(ai: row.worker?.ai)
                    Text(row.title).foregroundStyle(Tone.text)
                }
                .frame(width: min(178, width * 0.27), alignment: .leading)
                Text(row.line ?? "").foregroundStyle(Tone.muted)
                Spacer(minLength: 0)
            }
            .lineLimit(1)
            .frame(height: isLow ? 24 : 30)
            .contentShape(Rectangle())
        }
        .buttonStyle(DeskStyle(radius: 6))
    }

    private func terminal() {
        guard let id = studio.subject(plop) else { return }
        studio.aside.pick(.terminal, id)
        studio.unfoldAside()
    }
}
