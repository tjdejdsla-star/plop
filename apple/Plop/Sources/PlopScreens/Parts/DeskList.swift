#if os(macOS)
import PlopData
import PlopDesign
import SwiftUI

/// Mac 의 왼쪽 목록 칸 맨 위: 이름과 오른쪽 단추.
struct DeskListHead<Tail: View>: View {
    private let title: String
    private let tail: Tail

    init(_ title: String, @ViewBuilder tail: () -> Tail = { EmptyView() }) {
        self.title = title
        self.tail = tail()
    }

    var body: some View {
        HStack(spacing: 4) {
            Text(title).type(18, .semibold).tracking(-0.3).foregroundStyle(Tone.strong).lineLimit(1).accessibilityAddTraits(.isHeader)
            Spacer(minLength: 4)
            tail
        }
        .padding(.leading, 12)
        .padding(.trailing, 6)
        .frame(height: 46)
    }
}

/// 목록 안의 작은 구획 이름. 접을 수 있는 구획이면 `isOpen` 을 준다.
struct DeskCap: View {
    private let words: String
    private let isOpen: Binding<Bool>?

    init(_ words: String, isOpen: Binding<Bool>? = nil) {
        self.words = words
        self.isOpen = isOpen
    }

    var body: some View {
        if let isOpen {
            Button { withAnimation(Move.small) { isOpen.wrappedValue.toggle() } } label: {
                HStack(spacing: 5) {
                    name
                    Glyph(.down, 8.5, .semibold).rotationEffect(.degrees(isOpen.wrappedValue ? 0 : -90))
                }
                .foregroundStyle(Tone.faint)
                .padding(EdgeInsets(top: 14, leading: 12, bottom: 6, trailing: 12))
                .contentShape(Rectangle())
            }
            .buttonStyle(DimStyle())
            .accessibilityAddTraits(isOpen.wrappedValue ? [.isHeader, .isSelected] : .isHeader)
        } else {
            name.foregroundStyle(Tone.faint)
                .padding(EdgeInsets(top: 14, leading: 12, bottom: 6, trailing: 12))
                .frame(maxWidth: .infinity, alignment: .leading)
                .accessibilityAddTraits(.isHeader)
        }
    }

    private var name: some View { Text(words).type(12, .medium) }
}

/// 내 차례와 기록의 스레드 한 줄: AI 점, 이름과 그 아래 한 줄, 시각, 상태.
struct DeskThreadRow: View {
    let title: String
    let sub: String?
    let ai: AI?
    let time: String?
    /// nil 이면 상태의 자리도 없다.
    var mark: PlopDesign.Mark?
    var chosen = false
    let press: () -> Void

    var body: some View {
        Button(action: press) {
            HStack(alignment: .top, spacing: 8) {
                ZStack { if let ai { EngineDot(ai.dot, side: 7) } }.frame(width: 8, height: 18)
                VStack(alignment: .leading, spacing: 2) {
                    HStack(spacing: 6) {
                        Text(title).type(14, chosen ? .semibold : .medium).foregroundStyle(chosen ? Tone.strong : Tone.text).lineLimit(1)
                            .frame(maxWidth: .infinity, alignment: .leading)
                        if let time { Text(time).type(12).foregroundStyle(Tone.faint).monospacedDigit().lineLimit(1).fixedSize() }
                        if let mark { mark.frame(width: 14, height: 14) }
                    }
                    .frame(height: 18)
                    if let sub {
                        Text(sub).type(13).foregroundStyle(chosen ? Tone.muted : Tone.faint).lineLimit(1)
                            .padding(.trailing, 20)
                            .frame(maxWidth: .infinity, alignment: .leading)
                    }
                }
            }
            .padding(EdgeInsets(top: 8, leading: 10, bottom: 8, trailing: 8))
            .frame(minHeight: sub == nil ? 44 : 54)
        }
        .buttonStyle(DeskStyle(chosen: chosen, radius: 12, ink: Tone.text))
        .accessibilityElement(children: .combine)
        .accessibilityAddTraits(chosen ? [.isButton, .isSelected] : .isButton)
    }
}

/// AI 의 점과 이름. 아직 정해지지 않았으면 "자동".
struct DeskAgent: View {
    let ai: AI?

    var body: some View {
        HStack(spacing: 7) {
            ThreadDot(ai: ai)
            Text(ai?.name ?? say("자동")).lineLimit(1)
        }
        .accessibilityElement(children: .combine)
    }
}

extension Moment {
    /// 좁은 목록의 시각: 방금, 3분, 2시간, 12월 21일.
    static func brief(_ date: Date, now: Date = .now) -> String {
        let minutes = Int(now.timeIntervalSince(date) / 60)
        if minutes < 1 { return say("방금") }
        if minutes < 60 { return say("\(minutes)분") }
        if minutes < 24 * 60 { return say("\(minutes / 60)시간") }
        return date.formatted(.dateTime.month(.wide).day())
    }

    /// 24시간으로 적은 시각.
    static func clock24(_ date: Date) -> String {
        date.formatted(Date.VerbatimFormatStyle(format: "\(hour: .twoDigits(clock: .twentyFourHour, hourCycle: .zeroBased)):\(minute: .twoDigits)", timeZone: .current, calendar: .current))
    }
}
#endif
