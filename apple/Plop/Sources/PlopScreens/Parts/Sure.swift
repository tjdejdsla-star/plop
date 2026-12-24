import PlopData
import PlopStore
import SwiftUI

/// 시스템의 창으로 새 이름을 받거나, 지워도 되는지 한 번 묻는 것. 앱의 틀마다 하나이고 어느 줄에서든 이것을 부른다.
///
///     @Environment(\.sure) private var sure
///     sure.delete(project: name)
///     sure.delete(thread: row.id, isSlid: true)
@Observable public final class Sure {
    fileprivate enum Ask {
        case rename(String, done: (String) -> Void)
        case project(String, Busy?, done: () -> Void)
        case thread(Int, Busy?, done: () -> Void)
    }

    fileprivate var ask: Ask?
    /// 창이 사라지는 동안에도 물음의 글은 남아 있어야 해서 따로 쥔다.
    fileprivate var isOn = false
    fileprivate weak var plop: Plop?

    public nonisolated init() {}

    private func put(_ new: Ask) { (ask, isOn) = (new, true) }

    /// 프로젝트의 새 이름을 받는다. `done` 은 바뀐 이름으로 한 번 불린다.
    public func rename(project: String, done: @escaping (String) -> Void = { _ in }) { put(.rename(project, done: done)) }

    /// 프로젝트는 스레드까지 함께 가니 늘 묻는다. `done` 은 지운 뒤에.
    public func delete(project: String, done: @escaping () -> Void = {}) {
        Task { put(.project(project, await plop?.block(project: project), done: done)) }
    }

    /// 스레드는 하던 일이 있거나 줄을 밀어서(isSlid) 지울 때만 묻는다. 나머지는 바로 지우고 되돌릴 수 있게 둔다.
    public func delete(thread: Int, isSlid: Bool = false, done: @escaping () -> Void = {}) {
        Task {
            let busy = await plop?.block(thread: thread)
            if isSlid || busy?.canClose == false { return put(.thread(thread, busy, done: done)) }
            plop?.delete(threads: [thread])
            done()
        }
    }
}

private struct SureKey: EnvironmentKey {
    /// 틀이 넣어 주기 전에만 쓰인다. 읽을 때마다 새로 만들면 화면이 그때마다 다시 그려진다.
    nonisolated(unsafe) static let defaultValue = Sure()
}

public extension EnvironmentValues {
    var sure: Sure {
        get { self[SureKey.self] }
        set { self[SureKey.self] = newValue }
    }
}

extension View {
    /// 앱의 틀에서 한 번.
    func sure(of plop: Plop) -> some View { modifier(SureWindow(plop: plop)) }
}

private struct SureWindow: ViewModifier {
    let plop: Plop
    @State private var sure = Sure()
    @State private var name = ""

    func body(content: Content) -> some View {
        content
            .environment(\.sure, sure)
            .onAppear { sure.plop = plop }
            .onChange(of: sure.isOn) { if case .rename(let old, _) = sure.ask, sure.isOn { name = old } }
            .alert(title, isPresented: Bindable(sure).isOn) { buttons } message: { Text(about) }
    }

    private var title: String {
        switch sure.ask {
        case .rename, nil: say("프로젝트 이름")
        case .project(let name, _, _): say("‘\(name)’ 프로젝트를 삭제할까요?")
        case .thread: say("이 스레드를 삭제할까요?")
        }
    }

    @ViewBuilder private var buttons: some View {
        switch sure.ask {
        case .rename(let old, let done):
            TextField(say("이름"), text: $name)
            Button(say("취소"), role: .cancel) {}
            Button(say("바꾸기")) { rename(old, done) }
        case .project(let name, let busy, let done):
            Button(say("취소"), role: .cancel) {}
            Button(yes(busy), role: .destructive) {
                plop.delete(project: name, force: busy?.canClose == false)
                done()
            }
        case .thread(let id, let busy, let done):
            Button(say("취소"), role: .cancel) {}
            Button(yes(busy), role: .destructive) {
                plop.delete(threads: [id], force: busy?.canClose == false)
                done()
            }
        case nil: EmptyView()
        }
    }

    private var about: String {
        let back = say("최근 삭제된 항목에서 30일 동안 복구할 수 있어요.")
        return switch sure.ask {
        case .rename, nil: say("기호 자동 변경")
        case .project(_, let busy, _): [busy?.warning, busy.flatMap { $0.threads > 0 ? say("스레드 \($0.threads)개도 함께 삭제돼요.") : nil }, back].compactMap(\.self).joined(separator: " ")
        case .thread(_, let busy, _): [busy?.warning, back].compactMap(\.self).joined(separator: " ")
        }
    }

    private func yes(_ busy: Busy?) -> String { busy?.canClose == false ? say("멈추고 삭제") : say("삭제") }

    private func rename(_ old: String, _ done: @escaping (String) -> Void) {
        let new = name.split(whereSeparator: \.isWhitespace).joined(separator: " ")
        guard !new.isEmpty, new != old else { return }
        plop.rename(project: old, to: new)
        done(new)
    }
}

private extension Busy {
    /// 지우면 멈추는 것이 있을 때의 한마디.
    var warning: String? {
        guard !canClose else { return nil }
        let parts = [working > 0 ? say("AI 가 하는 일 \(working)개") : nil, waiting > 0 ? say("내 차례인 일 \(waiting)개") : nil].compactMap(\.self)
        return parts.isEmpty ? why ?? say("하는 중인 일도 멈춰요.") : say("\(parts.joined(separator: ", "))가 있어요. 삭제하면 멈춰요.")
    }
}
