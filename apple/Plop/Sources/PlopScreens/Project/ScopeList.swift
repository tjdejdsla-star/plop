import PlopData
import PlopDesign
import PlopStore
import SwiftUI

/// 프로젝트의 방에서 하는 말을 어디로 보낼지: 프로젝트 전체, 또는 고른 스레드들과 저마다의 개별 요청.
struct ScopeList: View {
    enum Slot: Hashable {
        case name(UUID), words(UUID)
        var aim: UUID { switch self { case .name(let id), .words(let id): id } }
    }

    let project: String
    @Binding var aims: [Aim]
    /// 커서가 간 스레드의 칸을 눈앞으로 굴린다.
    var reveal: ((UUID) -> Void)?
    @State private var filter = ""
    @FocusState private var slot: Slot?
    @Environment(Plop.self) private var plop
    @Environment(\.accessibilityReduceMotion) private var isCalm

    var body: some View {
        let rows = plop.threads.board.rooms[project] ?? [], most = plop.projects.room(project).value?.most ?? 12
        let shown = rows.filter { filter.isEmpty || $0.title.localizedCaseInsensitiveContains(filter) }
        VStack(alignment: .leading, spacing: 12) {
            whole
            if rows.count > 6 { TextField(say("스레드 찾기"), text: $filter).textFieldStyle(.plain).scopeWell() }
            VStack(spacing: 0) { ForEach(shown) { row in line(row, isFull: aims.count >= most) } }
            Button(action: open) { Label(say("새 스레드"), systemImage: Icon.plus.rawValue).frame(minHeight: 44).contentShape(Rectangle()) }
                .disabled(aims.count >= most)
            if aims.count >= most { Text(say("스레드는 최대 \(most)개")).type(13).foregroundStyle(Tone.faint) }
            if !filter.isEmpty, shown.isEmpty { Text(say("검색 결과 없음")).type(13).foregroundStyle(Tone.faint) }
            ForEach($aims) { $aim in
                ScopeCard(aim: $aim, name: aim.thread.flatMap { id in rows.first { $0.id == id } }.map(name), slot: $slot) { drop(aim.id) }.id(aim.id)
            }
        }
        .type(15)
        .foregroundStyle(Tone.text)
        .buttonStyle(.plain)
        .animation(isCalm ? nil : .easeOut(duration: 0.18), value: aims.map(\.id))
        .task(id: slot) { await follow() }
        .onAppear { if let first = aims.first, first.thread == nil, first.name.isEmpty { slot = .name(first.id) } }
        .task { await plop.threads.bench.watch() }
        .task { await plop.settings.engines.watch() }
    }

    private var whole: some View {
        Button { aims = [] } label: {
            HStack {
                Glyph(.talk, 15)
                Text(say("프로젝트 전체"))
                Spacer(minLength: 0)
                if aims.isEmpty { Glyph(.check, 15) }
            }
            .frame(minHeight: 43)
            .contentShape(Rectangle())
        }
        .accessibilityAddTraits(aims.isEmpty ? .isSelected : [])
    }

    private func line(_ row: Bench, isFull: Bool) -> some View {
        let isOn = aims.contains { $0.thread == row.id }
        return Button { flip(row) } label: {
            HStack(spacing: 10) {
                Image(systemName: isOn ? "checkmark.circle.fill" : "circle").foregroundStyle(isOn ? Tone.text : Tone.trace)
                Text(name(row)).lineLimit(2).multilineTextAlignment(.leading)
                Spacer(minLength: 6)
                if let ai = row.worker?.ai {
                    HStack(spacing: 5) {
                        EngineDot(ai.dot).accessibilityHidden(true)
                        Text(ai.name).type(12).foregroundStyle(Tone.faint).lineLimit(1)
                    }
                    .frame(maxWidth: 86, alignment: .trailing)
                }
                row.phase.treeMark
            }
            .frame(minHeight: 44)
            .contentShape(Rectangle())
        }
        .disabled(!isOn && isFull)
        .accessibilityAddTraits(isOn ? .isSelected : [])
    }

    /// 같은 이름이 또 있으면 번호를 붙여 가린다.
    private func name(_ row: Bench) -> String { plop.threads.board.twins.contains(row.id) ? "\(row.title) · #\(row.id)" : row.title }

    private func flip(_ row: Bench) {
        if let i = aims.firstIndex(where: { $0.thread == row.id }) { aims.remove(at: i) } else { aims.append(Aim(thread: row.id, title: row.title)) }
    }

    private func open() {
        let aim = Aim()
        aims.append(aim)
        slot = .name(aim.id)
    }

    private func drop(_ id: UUID) { aims.removeAll { $0.id == id } }

    /// 글자판과 아래 단추가 자리를 잡은 다음에 굴려야 이름과 할 말이 함께 보인다.
    private func follow() async {
        guard let slot, let reveal else { return }
        try? await Task.sleep(for: .milliseconds(isCalm ? 80 : 280))
        if !Task.isCancelled { reveal(slot.aim) }
    }
}

/// 고른 스레드 하나: 이름, 맡을 AI, 이 스레드에만 하는 말.
private struct ScopeCard: View {
    @Binding var aim: Aim
    /// 있는 스레드의 이름. 새 스레드면 nil.
    let name: String?
    var slot: FocusState<ScopeList.Slot?>.Binding
    let drop: () -> Void
    @Environment(Plop.self) private var plop

    var body: some View {
        VStack(alignment: .leading, spacing: 10) {
            HStack(spacing: 8) {
                if let name {
                    Text(name).lineLimit(2).type(14, .semibold)
                } else {
                    TextField(say("새 스레드 이름"), text: $aim.title)
                        .textFieldStyle(.plain)
                        .focused(slot, equals: .name(aim.id))
                        .frame(minHeight: 44)
                        .onSubmit { slot.wrappedValue = .words(aim.id) }
                }
                Spacer(minLength: 0)
                engine
                Button(action: drop) { Glyph(.close, 15).frame(width: 40, height: 44).contentShape(Rectangle()) }
                    .accessibilityLabel(say("\(name ?? aim.name) 선택 해제"))
            }
            TextField(say("개별 요청"), text: $aim.words, axis: .vertical)
                .lineLimit(2...6)
                .textFieldStyle(.plain)
                .focused(slot, equals: .words(aim.id))
                .accessibilityLabel(say("\(name ?? (aim.name.isEmpty ? say("새 스레드") : aim.name)) 개별 요청"))
                .scopeWell()
            if let fault = aim.fault, aim.thread != nil || !aim.title.isEmpty { Text(fault).type(13).foregroundStyle(Tone.faint) }
        }
        .padding(.vertical, 7)
    }

    private var engine: some View {
        let all = plop.settings.engines.value?.all.filter(\.canWork) ?? []
        return Menu {
            Button(say("기본 AI")) { aim.engine = nil }
            ForEach(all) { one in Button(one.name) { aim.engine = one.id } }
        } label: {
            Text(all.first { $0.id == aim.engine }?.name ?? aim.engine.flatMap { AI(engine: $0)?.name } ?? say("기본 AI")).type(13)
        }
        .fixedSize()
    }
}

private extension View {
    /// 옅은 판에 든 글 칸.
    func scopeWell() -> some View { padding(10).background(Tone.well, in: RoundedRectangle(cornerRadius: 10)) }
}

extension [Aim] {
    /// 이대로 보낼 수 있나. 고르는 사이에 다른 프로젝트로 옮겨 간 스레드에는 맡기지 않는다.
    func fits(_ rows: [Bench]) -> Bool { allSatisfy { aim in aim.fault == nil && (aim.thread.map { id in rows.contains { $0.id == id } } ?? true) } }
}
