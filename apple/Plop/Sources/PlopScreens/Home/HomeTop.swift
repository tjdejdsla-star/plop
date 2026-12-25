import PlopData
import PlopDesign
import PlopStore
import PlopWater
import SwiftUI

extension View {
    /// 아이폰 첫 화면의 위: 왼쪽 메뉴, 가운데 이음의 상태, 오른쪽 대화 기록. Mac 은 왼쪽 메뉴가 이것을 맡는다.
    func homeTop(_ plop: Plop, _ water: WaterDirector, isFresh: Bool) -> some View { modifier(HomeTop(plop: plop, water: water, isFresh: isFresh)) }
}

/// 머리줄 가운데: 하는 일이 있으면 도는 고리, 없으면 이어져 있는지 보이는 점. 알릴 것이 있을 때만 그 아래에 한 줄.
private struct HomePulse: View {
    let plop: Plop
    let water: WaterDirector
    /// 방금 있었던 일을 잠깐 말한다.
    @State private var news: String?
    @State private var clock: Task<Void, Never>?

    var body: some View {
        let isOnline = plop.reach == .live, isRunning = plop.work.going.contains { $0.isRunning }
        let words = words
        ZStack {
            if isOnline, isRunning {
                PlopDesign.Mark.running
            } else {
                Circle().fill(isOnline ? Tone.muted : Tone.trace).overlay { Sheen() }.frame(width: 7, height: 7)
                    .accessibilityElement()
                    .accessibilityLabel(isOnline ? say("연결됨") : say("연결 끊김"))
            }
            if let words { Text(words).type(.sub).foregroundStyle(Tone.faint).lineLimit(1).offset(y: 16).id(words).transition(.opacity) }
        }
        .padding(.horizontal, 64)
        .animation(.easeOut(duration: 0.2), value: words)
        .animation(.easeOut(duration: 0.2), value: isOnline)
        .accessibilityElement(children: .combine)
        .onChange(of: plop.sorting.failures) { tell { await hold(say("보내지 못했어요. 쓴 글은 그대로 있어요"), 4.2) } }
        .onChange(of: plop.sorting.parts) { _, new in if let new { tell { await split(new.jobs) } } }
        .onChange(of: plop.sorting.isUndecided) { _, isUndecided in
            guard isUndecided else { return }
            tell {
                try? await Task.sleep(for: .seconds(6))
                while !Task.isCancelled, plop.sorting.isUndecided { await hold(say("살펴보는 중"), 0.3) }
            }
        }
    }

    private func tell(_ act: @escaping () async -> Void) {
        clock?.cancel()
        clock = Task {
            await act()
            if !Task.isCancelled { news = nil }
        }
    }
    private func hold(_ words: String, _ seconds: Double) async {
        guard !Task.isCancelled else { return }
        news = words
        try? await Task.sleep(for: .seconds(seconds))
    }
    /// 방울들이 제 줄에 앉을 때까지는 나누는 중이다.
    private func split(_ jobs: [Int]) async {
        await hold(say("\(jobs.count)개로 나누는 중"), 0.8)
        for _ in 0..<40 where !water.isSettled && !Task.isCancelled { try? await Task.sleep(for: .milliseconds(100)) }
        await hold(say("\(jobs.count)개로 나눠 순서에 넣었어요"), 3.2)
    }

    private var words: String? {
        if plop.reach == .away { return say("Mac 에 닿지 않아요") }
        if let words = news ?? Self.talking(plop.home) { return words }
        guard plop.work.isPaused else { return nil }
        let running = plop.work.going.count { $0.isRunning }, waiting = plop.work.going.count
        if running > 0 { return say("\(running)개 하는 중 · 새 일은 잠깐 멈춤") }
        return waiting == 0 ? say("잠깐 멈춤") : say("잠깐 멈춤 · 일 \(waiting)개 기다림")
    }

    /// 보낸 말이 어디까지 갔나.
    private static func talking(_ home: Home) -> String? {
        if home.unsent.contains(where: { $0.state == .going }) { return say("읽는 중") }
        if home.answer?.isDone == false { return say("답하는 중") }
        return home.isThinking ? say("생각하는 중") : nil
    }
}

extension Job {
    /// 무엇을 할지 읽는 동안도 하는 중이다.
    var isRunning: Bool {
        switch phase {
        case .working, .sorting: true
        default: false
        }
    }
}

private struct HomeTop: ViewModifier {
    let plop: Plop
    let water: WaterDirector
    /// 안 본 답을 물방울이 품고 있다.
    let isFresh: Bool
    @Environment(\.go) private var go
    @Environment(\.openDrawer) private var openDrawer

    func body(content: Content) -> some View {
        #if os(iOS)
        content
            .topBar {
                HeadBar("plop", shown: false, lead: openDrawer.map { open in .menu { open() } }) {
                    GlassButton(.talk, isFresh ? say("대화 기록, 새 답") : say("대화 기록")) { go(.record) }
                        .overlay(alignment: .topTrailing) {
                            Circle().fill(Tone.strong).overlay { Sheen() }.frame(width: 7, height: 7).padding(11)
                                .scaleEffect(isFresh ? 1 : 0.01).opacity(isFresh ? 1 : 0).allowsHitTesting(false)
                        }
                        .animation(Move.small, value: isFresh)
                }
                .overlay { HomePulse(plop: plop, water: water) }
            }
            .toolbarVisibility(.hidden, for: .navigationBar)
        #else
        content
        #endif
    }
}
