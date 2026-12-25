import Foundation
import PlopData

extension Plop {
    // MARK: 쓸 AI

    /// 이 AI 를(계정이 여럿이면 함께) 쓰거나 쓰지 않는다. 켜면 모든 차례의 맨 뒤에 선다.
    public func set(engines ids: [String], on: Bool) {
        guard let first = ids.first, var roles = settings.engines.value?.roles else { return }
        let was = roles
        for role in Engines.Role.allCases {
            if !on {
                roles[role, default: []].removeAll { ids.contains($0.engine) }
                if roles[role, default: []].isEmpty { return _ = tell(say("역할마다 AI 가 하나는 있어야 해요")) }
            } else if !roles[role, default: []].contains(where: { ids.contains($0.engine) }) {
                roles[role, default: []].append(Engines.Seat(engine: first))
            }
        }
        guard roles != was else { return }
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

    /// 이 계정으로 바꾸거나, 로그인 창을 열거나, 목록에서 뺀다. 되었든 안 되었든 할 말이 온다.
    public func press(account: Account, _ act: API.AccountAct) async -> String {
        let cover = settings.accounts.cover { book in
            switch act {
            case .select: for i in book.ai.indices where book.ai[i].ai == account.ai { book.ai[i].isChosen = book.ai[i].id == account.id }
            case .remove: book.ai.removeAll { $0.id == account.id }
            case .login: break
            }
        }
        defer { settings.engines.touch() }
        do throws(Fault) {
            let said = try await wire.ask(API.account(account.id, act))
            cover(true)
            return said.isEmpty ? say("저장했어요.") : said
        } catch {
            cover(false)
            return error.line
        }
    }

    /// 열쇠를 주면 로그인 대신 그것으로 쓴다. 안 되면 그 까닭.
    public func add(account name: String, of ai: AI, key: String? = nil) async -> String? {
        let cover = settings.accounts.cover { _ in }
        do throws(Fault) {
            let said = try await wire.ask(API.add(account: name, of: ai, key: key))
            cover(true)
            settings.engines.touch()
            if !said.isEmpty { tell(said) }
            return nil
        } catch {
            cover(false)
            return error.line
        }
    }

    /// Claude 의 계정들이 이어받는 차례.
    public func order(accounts ids: [String]) {
        act(
            API.order(accounts: ids),
            settings.accounts.cover { book in
                let place = Dictionary(uniqueKeysWithValues: ids.enumerated().map { ($1, $0) })
                book.ai.sort { (place[$0.id] ?? 99) < (place[$1.id] ?? 99) }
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
