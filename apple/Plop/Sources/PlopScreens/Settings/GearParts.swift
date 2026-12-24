import PlopData
import PlopDesign
import PlopStore
import SwiftUI

/// 본체가 달라졌다고 알려 주지 않는 것들. 화면이 뜰 때마다 한 번 새로 가져온다.
struct GearLoaded<Value: Sendable & Equatable, Content: View>: View {
    private let shelf: Shelf<Value>
    private let content: (Value) -> Content

    init(_ shelf: Shelf<Value>, @ViewBuilder content: @escaping (Value) -> Content) {
        self.shelf = shelf
        self.content = content
    }

    var body: some View { SettingLoaded(shelf, content: content).onAppear { shelf.expire() } }
}

/// 카드 안에서 여러 칸을 적는 자리. 아래에 까닭과 단추가 온다.
///
///     FormCard(problem, yes: say("맡기기"), isReady: …) { await send() } no: { … } fields: { Field(…) }
struct FormCard<Fields: View>: View {
    private let problem: String?
    private let yes: String
    private let isReady: Bool
    private let send: () async -> Void
    private let cancel: (() -> Void)?
    private let fields: Fields
    @State private var isBusy = false

    init(
        _ problem: String?, yes: String, isReady: Bool, send: @escaping () async -> Void, no cancel: (() -> Void)? = nil, @ViewBuilder fields: () -> Fields
    ) {
        self.problem = problem
        self.yes = yes
        self.isReady = isReady
        self.send = send
        self.cancel = cancel
        self.fields = fields()
    }

    var body: some View {
        VStack(alignment: .leading, spacing: Space.medium) {
            fields
            if let problem { Hint(problem, .info) }
            HStack(spacing: Space.small) {
                if isBusy { PlopDesign.Mark.running }
                Spacer(minLength: 0)
                if let cancel { GlassButton(say("그만두기"), size: .small, action: cancel) }
                GlassButton(yes, nil, .main, size: .small, action: press).disabled(!isReady || isBusy)
            }
        }
        .padding(.horizontal, Space.row)
        .padding(.vertical, Space.medium)
        .onSubmit { if isReady, !isBusy { press() } }
    }

    private func press() {
        isBusy = true
        Task {
            await send()
            isBusy = false
        }
    }
}

/// 차례대로 할 일. 앞에 번호가 붙는다.
struct StepLines: View {
    let steps: [String]

    var body: some View {
        VStack(alignment: .leading, spacing: 6) {
            ForEach(Array(steps.enumerated()), id: \.offset) { i, step in
                HStack(alignment: .firstTextBaseline, spacing: Space.small) {
                    Text("\(i + 1)").type(.sub, .medium).foregroundStyle(Tone.faint).monospacedDigit().frame(minWidth: 12, alignment: .leading)
                    Text(step).type(.sub).foregroundStyle(Tone.text).frame(maxWidth: .infinity, alignment: .leading)
                }
            }
        }
        .fixedSize(horizontal: false, vertical: true)
    }
}

/// 되는지 안 되는지 한 줄.
struct CheckLine: View {
    enum State { case good, bad, unknown }
    private let title: String
    private let about: String?
    private let state: State

    init(_ title: String, _ about: String?, _ state: State) {
        self.title = title
        self.about = about
        self.state = state
    }

    var body: some View {
        LongRow(title, about) {
            switch state {
            case .good: Glyph(.check, 14, .semibold).foregroundStyle(Tone.strong).accessibilityLabel(say("잘 돼요"))
            case .bad: Glyph(.info, 15).foregroundStyle(Tone.muted).accessibilityLabel(say("안 돼요"))
            case .unknown: Text(say("아직 몰라요")).type(.sub).foregroundStyle(Tone.faint)
            }
        }
    }
}

extension Int {
    /// "21.3GB". 하나도 없으면 말로.
    var asSize: String { self > 0 ? formatted(.byteCount(style: .file)) : say("없음") }

    /// 디스크의 크기. "23.1GB", 큰 것은 "412GB".
    var asDisk: String {
        let giga = Double(self) / 1_000_000_000
        return "\(giga.formatted(.number.grouping(.never).precision(.fractionLength(giga < 100 ? 1 : 0))))GB"
    }
}
