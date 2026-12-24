import Foundation
import PlopData

extension Plop {
    // MARK: 신호

    /// 어디서 온 것까지 믿을지.
    public func trust(_ who: String, in signal: String, _ on: Bool) {
        let cover = auto.signals.cover { page in
            page.trusted[signal, default: []].removeAll { $0 == who }
            if on { page.trusted[signal, default: []].append(who) }
        }
        act(API.trust(who, in: signal, on), saying: on ? nil : say("뺐어요")) { cover($0 != nil) }
    }

    /// 말로 적은 것을 지켜보게 한다. 알아듣지 못했으면 되묻는 말이 답에 있다.
    public func watch(words: String) async -> WatchAnswer? {
        guard let answer = await get(API.watch(words: words)) else { return nil }
        if answer.isClear, let line = answer.line { tell(line) }
        auto.signals.touch()
        return answer
    }

    /// 다른 앱이 알릴 때 쓸 새 열쇠. 다시 볼 수 없으니 받은 자리에서 바로 보인다.
    public func newDoorKey() async -> String? {
        let key = await get(API.newDoorKey)
        auto.signals.touch()
        return key
    }

    public func forgetDoorKey() {
        let cover = auto.signals.cover { page in
            for i in page.sources.indices { page.sources[i].door?.hasKey = false }
        }
        act(API.forgetDoorKey, isSeen: true) { cover($0 != nil) }
    }

    public func testDoor() { act(API.testDoor) }

    // MARK: 내 기능

    /// 말한 대로 고친다. 고친 뒤에 7초 동안 되돌릴 수 있다. 됐으면 참.
    public func fix(addon: String, _ words: String) async -> Bool {
        guard let done = await get(API.fix(addon: addon, words)) else { return false }
        auto.addons.touch()
        let line = done.line ?? say("고쳤어요")
        if done.canUndo {
            back = Back(word: tell(line, .undo, for: Self.undoTime), call: API.undoFix(addon: addon)) { [auto] in auto.addons.touch() }
        } else {
            tell(line)
        }
        return true
    }

    public func set(addon: String, prompt: String) { act(API.set(addon: addon, prompt: prompt), auto.addons.cover { rows in
        if let i = rows.firstIndex(where: { $0.id == addon }) { rows[i].asked = prompt }
    }) }

    /// 계획의 단추를 누른다. 붙였으면 그 기능의 이름표를 준다.
    public func press(plan id: String, _ act: Need.Act) async -> PlanAnswer? {
        guard case .call(let call) = act.move, let answer = await get(API.press(plan: call)) else { return nil }
        if let line = answer.line { tell(line) }
        auto.addons.touch()
        auto.plan(id).touch()
        return answer
    }
}

extension Auto {
    /// 계획이 다 설 때까지 다시 묻는다. 본체는 계획이 섰다는 소식을 보내지 않아서, 짜는 동안만 이렇게 한다.
    public func wait(plan id: String) async {
        let shelf = plan(id)
        await shelf.settle()
        while !Task.isCancelled, shelf.fault == nil, shelf.value?.isThinking == true {
            try? await Task.sleep(for: .seconds(1.5))
            if !Task.isCancelled { await shelf.reload() }
        }
    }
}
