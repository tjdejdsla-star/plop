import PlopData
import PlopDesign
import PlopWater
import SwiftUI

/// 맡긴 일 한 줄. 왼쪽에 작은 물방울, 제목 아래에 맡은 AI 와 지금 하는 것, 오른쪽에 상태.
struct HomeJobRow: View {
    let line: HomeJobs.Line
    let press: () -> Void

    var body: some View {
        Button(action: press) {
            HStack(spacing: 14) {
                WaterSeat(line.id, radius: HomeDrop.one)
                    .opacity(line.isIdle ? 0.55 : 1)
                    .frame(width: 24, height: 24)
                VStack(alignment: .leading, spacing: Space.tight) {
                    Text(line.title).tracking(-0.35).type(.row, .medium).foregroundStyle(line.isIdle ? Tone.text : Tone.strong).lineLimit(2)
                    under
                }
                .multilineTextAlignment(.leading)
                Spacer(minLength: 0)
                line.mark.padding(.trailing, pick(0, -1))
            }
            .padding(.horizontal, Space.tight)
            .padding(.vertical, 10)
            .frame(minHeight: 64)
            .contentShape(Rectangle())
        }
        .buttonStyle(HomePress())
        .accessibilityElement(children: .combine)
        .accessibilityHint(say("일을 열어요"))
        .heldMenu { [[MenuItem(say("열어 보기"), .out, action: press)]] }
    }

    private var under: some View {
        HStack(spacing: 6) {
            if let ai = line.ai { EngineDot(ai.dot, side: 6) }
            Text(line.sub).type(.sub).foregroundStyle(line.hasStopped ? Tone.strong : Tone.faint).lineLimit(1)
            if let part = line.part { HomePart(part: part).padding(.leading, Space.tight) }
        }
    }
}

/// 같은 프로젝트의 일을 묶은 한 줄. 누르면 그 자리에서 펼쳐진다.
struct HomePileRow: View {
    let pile: HomeJobs.Pile
    let isOpen: Bool
    let press: () -> Void

    var body: some View {
        Button(action: press) {
            HStack(spacing: 10) {
                WaterSeat(pile.id, radius: HomeDrop.many).frame(width: 24, height: 22)
                VStack(alignment: .leading, spacing: Space.tight) {
                    HStack(alignment: .firstTextBaseline, spacing: 7) {
                        Text(pile.name).tracking(-0.3).type(.row, .semibold).foregroundStyle(Tone.strong).lineLimit(1)
                        Text("\(pile.lines.count)").type(14.5, .medium).foregroundStyle(Tone.faint)
                            .contentTransition(.numericText(value: Double(pile.lines.count)))
                    }
                    Text(words).type(13.5).foregroundStyle(Tone.faint).lineLimit(1)
                }
                Spacer(minLength: 0)
                Glyph(.next, 13).foregroundStyle(Tone.faint)
                    .rotationEffect(.degrees(isOpen ? 90 : 0))
                    .animation(.spring(response: 0.34, dampingFraction: 0.78), value: isOpen)
            }
            .padding(.vertical, Space.small)
            .contentShape(Rectangle())
        }
        .buttonStyle(HomePress())
        .accessibilityElement(children: .combine)
        .accessibilityHint(isOpen ? say("누르면 접혀요") : say("누르면 묶인 일이 펼쳐져요"))
    }

    private var words: String {
        let waiting = pile.lines.count - pile.running
        if pile.running == 0 { return say("\(waiting)개 차례를 기다려요") }
        return waiting == 0 ? say("\(pile.running)개 하는 중") : say("\(pile.running)개 하는 중 · \(waiting)개 기다림")
    }
}

/// 펼친 묶음의 끝: 다음 몇 줄을 더 꺼내거나, 너무 많으면 프로젝트로 간다.
struct HomePileEnd: View {
    let words: String
    let left: Int?
    let opens: Bool
    let press: () -> Void

    var body: some View {
        Button(action: press) {
            HStack(spacing: 6) {
                Text(words).type(14.5, .medium).foregroundStyle(opens ? Tone.strong : Tone.faint)
                if let left { Text(say("남은 \(left)개")).type(13.5).foregroundStyle(opens ? Tone.faint : Tone.trace) }
                Spacer(minLength: 0)
                if opens { Glyph(.next, 11, .semibold).foregroundStyle(Tone.trace) }
            }
            .padding(.leading, 48)
            .padding(.trailing, Space.tight)
            .padding(.vertical, opens ? 11 : 10)
            .contentShape(Rectangle())
        }
        .buttonStyle(HomePress())
    }
}

/// 줄 앞에 앉는 작은 물방울의 크기. 맡기면 큰 물방울에서 갈라져 나와 앉고, 끝나면 돌아간다.
enum HomeDrop { static let one = 8.4, many = 10.4 }

private struct HomePress: ButtonStyle {
    func makeBody(configuration: Configuration) -> some View {
        let isPressed = configuration.isPressed
        configuration.label
            .background(Tone.fill.opacity(isPressed ? 1 : 0).animation(.easeOut(duration: isPressed ? 0.08 : 0.16), value: isPressed))
    }
}
