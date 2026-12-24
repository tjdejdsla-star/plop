import PlopData
import PlopDesign
import PlopStore
import SwiftUI

/// 일 하나를 누가, 얼마나 공들여 할지 고르는 화면. 일, 단계, 결과의 "AI 바꾸기"와 "모델 바꿔 다시 하기"가 모두 이것을 연다.
struct SeatPage: View {
    let job: Int
    /// 끝난 일을 처음부터 다시 맡긴다.
    let again: Bool
    @State private var seat: Engines.Seat?
    /// 지금 맡은 AI 를 골라 둔 채로 연다. 한 번 골라 두면 그 뒤에 온 소식이 고른 것을 되돌리지 않는다.
    @State private var isSeeded = false
    @State private var isSaving = false
    /// 본체가 받지 않은 까닭. 화면을 닫지 않고 단추 위에 적어 다른 것을 고를 수 있게 한다.
    @State private var refusal: String?
    @Environment(Plop.self) private var plop
    @Environment(\.leave) private var leave
    @Environment(\.go) private var go

    var body: some View {
        let engines = plop.settings.engines.value?.all.filter { !$0.isHidden }
        Leaf("", .bare, width: Extent.reading) {
            Column(width: Extent.reading) {
                VStack(alignment: .leading, spacing: 26) {
                    head
                    if let engines { SeatChoices(engines: engines, seat: $seat) }
                    if engines == nil || !isSeeded { Text(say("고를 수 있는 AI 를 불러오는 중이에요")).type(.sub).foregroundStyle(Tone.faint) }
                }
                .padding(.top, 4)
                .padding(.bottom, 28)
                .animation(Move.small, value: seat)
            }
            .bottomBar { dock(engines ?? []) }
        }
        .onChange(of: seat) { refusal = nil }
        .task { await plop.settings.engines.watch() }
        .task(id: engines == nil || page == nil) { seed(engines) }
    }

    private var page: JobPage? { plop.work.page(job: job).value }

    private var head: some View {
        VStack(alignment: .leading, spacing: 8) {
            Text(say("누가, 얼마나 공들여 할지")).tracking(-0.5).type(24, .semibold).foregroundStyle(Tone.strong).accessibilityAddTraits(.isHeader)
            if let page { Text(page.job.title).type(.plain).foregroundStyle(Tone.muted).lineLimit(2) }
            Text(say("plop이 일에 맞는 AI를 고르고, 한도가 차면 다른 AI로 바꿔요.")).type(.sub).foregroundStyle(Tone.faint)
                .fixedSize(horizontal: false, vertical: true).padding(.top, 2)
        }
        .task { plop.work.page(job: job).know() }
    }

    private func dock(_ engines: [PlopData.Engine]) -> some View {
        let isResting = seat.map { seat in engines.first { $0.id == seat.engine }?.canWork != true } ?? false
        return VStack(spacing: 10) {
            if let refusal {
                Text(refusal).type(.aside).foregroundStyle(Tone.strong)
                    .fixedSize(horizontal: false, vertical: true)
                    .frame(maxWidth: .infinity, alignment: .leading)
                    .padding(.horizontal, 14)
                    .padding(.vertical, 12)
                    .background(Tone.fill, in: RoundedRectangle(cornerRadius: 14, style: .continuous))
                    .transition(.opacity)
                    .accessibilityAddTraits(.updatesFrequently)
            }
            GlassButton(isSaving ? say("바꾸는 중") : again ? say("이렇게 다시 하기") : say("이렇게 바꾸기"), nil, .main, size: .mid, wide: true) { Task { await save() } }
                .disabled(!isSeeded || isSaving || isResting)
        }
        .padding(.top, 10)
        .padding(.bottom, 12)
        .frame(maxWidth: Extent.reading)
        .padding(.horizontal, Space.side)
        .animation(Move.small, value: refusal)
    }

    private func seed(_ engines: [PlopData.Engine]?) {
        guard !isSeeded, let engines, let page else { return }
        isSeeded = true
        guard let worker = page.job.pick?.worker ?? page.job.worker else { return }
        seat = engines.lazy.compactMap { $0.seat(of: worker) }.first
    }

    private func save() async {
        isSaving = true
        refusal = await plop.configure(job: job, to: seat, again: again)
        isSaving = false
        if refusal != nil {
            // 그사이 쉬게 된 AI 가 줄에 바로 보이게
            plop.settings.engines.refresh()
        } else {
            leave?()
        }
    }
}

/// 맡을 AI, 그 AI 의 모델, 공들이는 정도.
private struct SeatChoices: View {
    let engines: [PlopData.Engine]
    @Binding var seat: Engines.Seat?

    var body: some View {
        group(say("맡을 AI")) {
            line(say("알아서"), say("plop 이 일에 맞게 골라요"), isOn: seat == nil) { seat = nil }
            ForEach(engines) { engine in
                divider
                line(engine.work, engine.pause, dot: engine.ai.dot, name: engine.name, isOn: seat?.engine == engine.id) { seat = Engines.Seat(engine: engine.id) }
                    .disabled(!engine.canWork)
                    .opacity(engine.canWork ? 1 : 0.45)
            }
        }
        if let engine, !engine.models.isEmpty {
            group(say("모델")) {
                line(say("알아서"), say("이 AI 안에서 알맞은 것으로"), isOn: seat?.model == nil) { pick(nil) }
                ForEach(engine.models) { model in
                    divider
                    line(model.title ?? model.name, model.note, name: model.name, isOn: seat?.model == model.id) { pick(model) }
                }
            }
            .transition(.opacity.combined(with: .move(edge: .top)))
        }
        if !efforts.isEmpty { effort.transition(.opacity) }
    }

    private var engine: PlopData.Engine? { engines.first { $0.id == seat?.engine } }

    /// 보통, 높음, 최대. 최대가 없는 모델은 그다음으로 높은 것이 최대다.
    private var efforts: [Effort] {
        guard let engine else { return [] }
        let all = engine.efforts(of: seat?.model)
        let top: Effort? = all.contains(.max) ? .max : all.contains(.xhigh) ? .xhigh : nil
        var out = [Effort.medium, .high].filter(all.contains) + [top].compactMap(\.self)
        // 네 칸에 없는 것을 전에 골라 두었으면 그것도 보인다
        if let now = seat?.effort, all.contains(now), !out.contains(now) { out.append(now) }
        return out
    }

    private func pick(_ model: PlopData.Engine.Model?) {
        seat?.model = model?.id
        if let now = seat?.effort, !efforts.contains(now) { seat?.effort = nil }
    }

    // MARK: 조각

    private var divider: some View { Rectangle().fill(Tone.line).frame(height: 0.5).padding(.leading, 46) }

    private func group<Lines: View>(_ title: String, @ViewBuilder lines: () -> Lines) -> some View {
        VStack(alignment: .leading, spacing: 10) {
            header(title)
            VStack(spacing: 0, content: lines).background(Tone.fill, in: RoundedRectangle(cornerRadius: 18, style: .continuous))
        }
    }

    private func header(_ title: String) -> some View {
        Text(title).type(.sub, .semibold).foregroundStyle(Tone.muted).padding(.leading, 4).accessibilityAddTraits(.isHeader)
    }

    private func line(
        _ title: String, _ sub: String?, dot: PlopDesign.Engine? = nil, name: String? = nil, isOn: Bool, action: @escaping () -> Void
    ) -> some View {
        Button(action: action) {
            HStack(spacing: 14) {
                ZStack { if let dot { EngineDot(dot, side: 10) } }.frame(width: 18)
                VStack(alignment: .leading, spacing: 2) {
                    Text(title).type(.value, isOn ? .semibold : .regular).foregroundStyle(Tone.strong)
                    if let sub { Text(sub).type(12.5).foregroundStyle(Tone.faint) }
                }
                .lineLimit(1)
                Spacer(minLength: 8)
                Glyph(.check, 14, .semibold).foregroundStyle(Tone.strong).opacity(isOn ? 1 : 0).scaleEffect(isOn ? 1 : 0.6)
            }
            .padding(.horizontal, 14)
            .frame(minHeight: sub == nil ? 50 : 58)
            .contentShape(Rectangle())
        }
        .buttonStyle(.plain)
        .feel(isOn)
        .accessibilityLabel([name, title, sub].compactMap(\.self).joined(separator: ", "))
        .accessibilityAddTraits(isOn ? .isSelected : [])
    }

    private var effort: some View {
        VStack(alignment: .leading, spacing: 10) {
            header(say("공들이는 정도"))
            HStack(spacing: 6) {
                stop(say("알아서"), isOn: seat?.effort == nil) { seat?.effort = nil }
                ForEach(efforts, id: \.self) { one in
                    stop(one == .xhigh && !efforts.contains(.max) ? say("최대") : one.name, isOn: seat?.effort == one) { seat?.effort = one }
                }
            }
            .padding(4)
            .background(Tone.fill, in: Capsule())
            Text(say("높을수록 꼼꼼하지만 오래 걸리고 사용량을 더 써요.")).type(12.5).foregroundStyle(Tone.faint).padding(.leading, 4)
        }
    }

    private func stop(_ words: String, isOn: Bool, action: @escaping () -> Void) -> some View {
        Button(action: action) {
            Text(words).type(14, isOn ? .semibold : .regular).foregroundStyle(isOn ? Tone.inverse : Tone.strong)
                .lineLimit(1)
                .minimumScaleFactor(0.8)
                .frame(maxWidth: .infinity)
                .frame(minHeight: 36)
                .background { if isOn { Capsule().fill(Tone.strong) } }
                .contentShape(Capsule())
        }
        .buttonStyle(.plain)
        .feel(isOn)
        .accessibilityAddTraits(isOn ? .isSelected : [])
    }
}

private extension PlopData.Engine {
    /// 무엇을 잘하는지. 이름 대신 하는 일로 고르고, 이름은 색 점과 화면 읽기가 알린다.
    var work: String {
        switch ai {
        case .claude: say("깊이 생각하고 고치는 일")
        case .gemini: say("찾아보기 · 긴 자료 읽기")
        case .codex: say("코드 바꾸기")
        default: name
        }
    }

    /// 지금 고를 수 없으면 그 까닭.
    var pause: String? { canWork ? nil : isUsable ? restLine ?? whyOff : whyOff ?? say("지금은 꺼져 있어요") }
}
