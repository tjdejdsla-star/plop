import Foundation
import PlopData

extension Plop {
    // MARK: 쓸 AI

    /// 이 AI 를(계정이 여럿이면 함께) 쓰거나 쓰지 않는다. 켜면 일하는 차례의 맨 뒤에 선다.
    public func set(engines ids: [String], on: Bool) {
        guard let first = ids.first, var roles = settings.engines.value?.roles else { return }
        if on {
            guard !roles[.work, default: []].contains(where: { ids.contains($0.engine) }) else { return }
            roles[.work, default: []].append(Engines.Seat(engine: first))
        } else {
            for role in roles.keys { roles[role]?.removeAll { ids.contains($0.engine) } }
            // 혼자 맡던 역할이 비지 않게 남은 AI 가 이어받는다. 남은 AI 가 없으면 본체가 까닭을 말한다
            let left = [Engines.Role.work, .talk, .plan].lazy.compactMap { roles[$0]?.first?.engine }.first
            for role in roles.keys where roles[role]?.isEmpty ?? true { roles[role] = left.map { [Engines.Seat(engine: $0)] } }
        }
        act(API.set(roles: roles), settings.engines.cover { $0.roles = roles })
    }

    /// 새로 깐 AI 와 이 컴퓨터에서 도는 다른 AI 를 함께 찾는다.
    public func findAIs() {
        findEngines()
        act(API.findOtherAIs, settings.otherAIs.cover { _ in })
    }

    public func set(otherAI id: String, on: Bool) {
        act(
            API.set(otherAI: id, on: on),
            settings.otherAIs.cover { rows in
                if let i = rows.firstIndex(where: { $0.id == id }) { rows[i].isOn = on }
            }, settings.engines.cover { _ in })
    }

    /// 주소를 아는 AI 를 붙인다. 붙였으면 참.
    public func add(ai name: String, at address: String, model: String?, key: String?) async -> Bool {
        await act(API.add(ai: name, at: address, model: model, key: key), settings.otherAIs.cover { _ in }, settings.engines.cover { _ in }).value
    }

    public func set(model id: String, of engine: String, on: Bool) {
        act(
            API.set(model: id, of: engine, on: on),
            settings.engines.cover { engines in
                guard let i = engines.all.firstIndex(where: { $0.id == engine }) else { return }
                engines.all[i].models.removeAll { $0.id == id }
                if on { engines.all[i].models.append(Engine.Model(named: id)) }
            })
    }

    /// 이 AI 가 왜 안 되는지 살펴본다.
    public func checkup(engine: String) async -> String? { await get(API.checkup(engine: engine)) }

    // MARK: 계정

    /// 이 계정으로 바꾸거나, 로그인 창을 열거나, 목록에서 뺀다.
    public func press(account: Account, _ act: API.AccountAct) async {
        let cover = settings.accounts.cover { rows in
            switch act {
            case .select: for i in rows.indices where rows[i].ai == account.ai { rows[i].isChosen = rows[i].id == account.id }
            case .remove: rows.removeAll { $0.id == account.id }
            case .login: break
            }
        }
        settle(await get(API.account(account.id, act)), cover)
    }

    /// 열쇠를 주면 로그인 대신 그것으로 쓴다. 더했으면 참.
    public func add(account name: String, of ai: AI, key: String? = nil) async -> Bool {
        let said = await get(API.add(account: name, of: ai, key: key))
        settle(said, settings.accounts.cover { _ in })
        return said != nil
    }

    private func settle(_ said: String?, _ cover: Cover) {
        cover(said != nil)
        settings.engines.touch()
        if let said, !said.isEmpty { tell(said) }
    }

    /// Claude 의 계정들이 이어받는 차례.
    public func order(accounts ids: [String]) {
        act(
            API.order(accounts: ids),
            settings.accounts.cover { rows in
                let place = Dictionary(uniqueKeysWithValues: ids.enumerated().map { ($1, $0) })
                rows.sort { (place[$0.id] ?? 99) < (place[$1.id] ?? 99) }
            }, settings.engines.cover { _ in })
    }

    /// 로그인했는지 다시 물어본다.
    public func refreshAccounts() async {
        if let new = await get(API.accountsAgain) { settings.accounts.put(new) }
    }

    // MARK: 권한

    public func set(modes: [String: Permission.Mode]) {
        act(
            API.set(modes: modes),
            settings.permission.cover { p in
                for i in p.kinds.indices { p.kinds[i].mode = modes[p.kinds[i].id] ?? p.kinds[i].mode }
                for g in p.groups.indices {
                    for i in p.groups[g].kinds.indices { p.groups[g].kinds[i].mode = modes[p.groups[g].kinds[i].id] ?? p.groups[g].kinds[i].mode }
                }
            })
    }

    /// 이 Mac 의 권한을 켜는 자리를 연다.
    @discardableResult
    public func open(access door: Access.Door) -> Task<Bool, Never> { act(API.open(access: door), settings.access.cover { _ in }) }
}
