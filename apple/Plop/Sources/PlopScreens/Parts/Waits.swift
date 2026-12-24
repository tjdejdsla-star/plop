import PlopDesign
import PlopWater
import SwiftUI

/// 답을 기다리는 자리: 물방울 셋. 오래 걸리면 옆에 무엇을 하는지 옅게 비쳐 멈춘 것이 아님을 알린다.
public struct Waits: View {
    private let words: String?
    @State private var late: String?

    /// words 를 주면 처음부터 그 말이 보인다.
    public init(_ words: String? = nil) { self.words = words }

    public var body: some View {
        let shown = words ?? late
        HStack(spacing: Space.medium) {
            WaterTrio(paper: Tone.page)
            if let shown { Text(shown).type(12.5).foregroundStyle(Tone.faint).lineLimit(2).transition(.opacity) }
        }
        .frame(minHeight: 28, alignment: .leading)
        .animation(.easeOut(duration: 0.35), value: shown)
        .task {
            guard words == nil else { return }
            try? await Task.sleep(for: .milliseconds(3500))
            if !Task.isCancelled { late = say("생각하는 중") }
            try? await Task.sleep(for: .milliseconds(5500))
            if !Task.isCancelled { late = say("살펴보는 중") }
        }
        .accessibilityElement(children: .ignore)
        .accessibilityLabel(shown ?? say("답을 준비하는 중"))
    }
}
