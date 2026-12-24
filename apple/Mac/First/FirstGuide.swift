import PlopData
import PlopDesign
import PlopScreens
import PlopStore
import SwiftUI

/// 처음 켠 사람에게 보이는 장면들. 화면마다 그림 하나, 말 한 줄, 단추 하나. 무엇이든 나중으로 미룰 수 있다.
struct FirstGuide: View {
    /// 옛 plop 이 있으면 그것부터 가져온다. 뒤의 장면에서 만든 것을 가져온 자료가 덮지 않게.
    enum Step: String, CaseIterable { case hello, moving, ai, folder, doors, notice, phone, end }

    let plop: Plop
    let began: () -> Void
    let done: () -> Void
    @State private var step: Step
    /// 보일 것이 없어 건너뛴 장면. 뒤로 갈 때도 서지 않는다.
    @State private var skipped: Set<Step> = []
    /// 알림을 받겠다고 했나. 묻지 않았으면 nil.
    @State private var allows: Bool?

    init(plop: Plop, at step: Step = .hello, began: @escaping () -> Void = {}, done: @escaping () -> Void) {
        self.plop = plop
        self.began = began
        self.done = done
        _step = State(initialValue: step)
    }

    var body: some View {
        ZStack {
            switch step {
            case .hello: FirstHello(plop: plop, next: begin)
            case .moving: FirstMoving(next: next, skip: skip)
            case .ai: FirstAI(plop: plop, next: next)
            case .folder: FirstFolder(plop: plop, next: next)
            case .doors: FirstDoors(plop: plop, next: next)
            case .notice: FirstNotice(allows: $allows, next: next, skip: skip)
            case .phone: FirstPhone(next: next)
            case .end: FirstEnd(finish: finish)
            }
        }
        .padding(.bottom, Space.medium)
        .transition(.opacity)
        .animation(Move.small, value: step)
        .frame(maxWidth: .infinity, maxHeight: .infinity)
        .background(Tone.page)
        .overlay(alignment: .topLeading) {
            if step != .hello { GlassButton(.back, say("뒤로"), action: back).padding(.leading, Space.medium).padding(.top, 44) }
        }
    }

    private func begin() {
        began()
        next()
    }

    private func next() { move(1) }
    private func back() { move(-1) }

    private func skip() {
        skipped.insert(step)
        next()
    }

    private func move(_ by: Int) {
        let all = Step.allCases.filter { !skipped.contains($0) || $0 == step }
        guard let at = all.firstIndex(of: step), all.indices.contains(at + by) else { return }
        step = all[at + by]
    }

    private func finish() {
        Task {
            // 권한 단계는 여기서 묻지 않는다. 지금 것(처음이면 Basic)을 그대로 둔다
            await plop.settings.permission.settle()
            plop.finishFirstRun(level: plop.settings.permission.value?.level ?? .basic, allowsNotice: allows)
            plop.pens[.home].isTyping = true
            done()
        }
    }
}
