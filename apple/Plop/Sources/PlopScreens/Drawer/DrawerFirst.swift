import PlopData
import PlopDesign
import PlopStore
import SwiftUI

/// 처음 쓰는 며칠 동안 서랍에 놓이는 작은 상자: 해 볼 것 셋과 얼마나 해 봤는지.
struct DrawerFirst: View {
    @Environment(Plop.self) private var plop
    @Environment(\.stand) private var stand
    @Environment(\.go) private var go

    var body: some View {
        ZStack {
            if let first = plop.home.firstRun, !first.tasks.isEmpty { box(first).transition(.opacity) }
        }
        .animation(.easeOut(duration: 0.24), value: plop.home.firstRun?.tasks)
    }

    private func box(_ first: FirstRun) -> some View {
        VStack(alignment: .leading, spacing: 0) {
            HStack(spacing: Space.small) {
                Text(say("처음 해 볼 것")).type(.sub, .semibold).foregroundStyle(Tone.strong)
                Text("\(first.done.count)/\(first.tasks.count)").type(.sub, .medium).foregroundStyle(Tone.faint)
                Spacer(minLength: 0)
                Button { plop.closeFirstRun() } label: {
                    Glyph(.close, 11, .semibold).foregroundStyle(Tone.faint).frame(width: 24, height: 24).contentShape(Rectangle())
                }
                .buttonStyle(.plain)
                .accessibilityLabel(say("처음 해 볼 것 닫기"))
            }
            Capsule().fill(Tone.chosen)
                .overlay {
                    Capsule().fill(Tone.strong).scaleEffect(x: CGFloat(first.done.count) / CGFloat(first.tasks.count), anchor: .leading)
                }
                .frame(height: 3)
                .padding(.top, 10)
                .padding(.bottom, 6)
                .animation(.easeOut(duration: 0.4), value: first.done)
            if first.hasNoAI { line(say("AI 잇기"), isDone: false) { go(.settings(.ai)) } }
            ForEach(first.tasks, id: \.self) { task in
                line(task.name, isDone: first.done.contains(task)) { start(task) }
            }
        }
        .padding(.horizontal, 14).padding(.top, 14).padding(.bottom, Space.small)
        .background(Tone.hover, in: RoundedRectangle(cornerRadius: Round.small, style: .continuous))
        .padding(.top, Space.medium)
        .padding(.bottom, 10)
    }

    private func line(_ words: String, isDone: Bool, press: @escaping () -> Void) -> some View {
        Button(action: press) {
            HStack(spacing: 10) {
                Circle().strokeBorder(isDone ? Tone.strong : Tone.faint.opacity(0.7), lineWidth: 1.5)
                    .overlay {
                        if isDone { Circle().fill(Tone.strong).overlay { Glyph(.check, 8, .heavy).foregroundStyle(Tone.inverse) } }
                    }
                    .frame(width: 16, height: 16)
                Text(words).type(.sub).foregroundStyle(isDone ? Tone.faint : Tone.muted).lineLimit(1)
                Spacer(minLength: 0)
            }
            .frame(minHeight: 32)
            .contentShape(Rectangle())
        }
        .buttonStyle(.plain)
        .disabled(isDone)
        .accessibilityValue(isDone ? say("했어요") : "")
    }

    private func start(_ task: FirstRun.Task) {
        switch task {
        case .send:
            stand(.home)
            plop.pens[.home].put(say("이번 주말에 갈 만한 전시를 세 곳 찾아 줘"))
        case .phone: go(.settings(.phones))
        case .schedule: stand(.auto(.bookings))
        }
    }
}

extension FirstRun.Task {
    var name: String {
        switch self {
        case .send: say("한 줄 맡겨 보기")
        case .phone: say("아이폰 잇기")
        case .schedule: say("예약 하나 만들기")
        }
    }
}
