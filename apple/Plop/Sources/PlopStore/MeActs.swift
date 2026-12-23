import Foundation
import PlopData

extension Plop {
    // MARK: 나

    public func remember(_ text: String, kind: String? = nil) {
        act(
            API.remember(text, kind: kind),
            settings.me.cover { me in
                let id = (me.facts.map(\.id).max() ?? 0) + 1
                let fact = AboutMe.Fact(id: id, text: text, kind: kind ?? "etc", kindName: me.kinds.first { $0.id == kind }?.name)
                me.facts.insert(fact, at: me.facts.firstIndex { !$0.isPinned } ?? me.facts.endIndex)
            })
    }

    public func edit(fact: AboutMe.Fact, text: String? = nil, kind: String? = nil, isPinned: Bool? = nil) {
        act(
            API.edit(fact: fact.id, text: text, kind: kind, isPinned: isPinned),
            settings.me.cover { me in
                guard let i = me.facts.firstIndex(where: { $0.id == fact.id }) else { return }
                if let text { me.facts[i].text = text }
                if let kind { (me.facts[i].kind, me.facts[i].kindName) = (kind, me.kinds.first { $0.id == kind }?.name) }
                if let isPinned { me.facts[i].isPinned = isPinned }
            })
    }

    public func forget(fact: AboutMe.Fact) {
        later(say("기억에서 지웠어요"), API.forget(fact: fact.id), settings.me.cover { me in me.facts.removeAll { $0.id == fact.id } })
    }

    public func forgetAllFacts() { later(say("기억을 모두 지웠어요"), API.forgetAllFacts, settings.me.cover { $0.facts = [] }) }
    public func bringFactsBack() { act(API.bringFactsBack, settings.me.cover { $0.forgotten = 0 }) }
    public func set(memory on: Bool) { act(API.set(memory: on), settings.me.cover { $0.isOn = on }) }
    public func set(learning: AboutMe.Learning) { act(API.set(learning: learning), settings.me.cover { $0.learning = learning }) }

    /// 기억할지 물어본 것에 답한다.
    public func settle(maybe: AboutMe.Fact, keep: Bool) {
        act(
            API.settle(maybe: maybe.id, keep: keep),
            settings.me.cover { me in
                me.maybe.removeAll { $0.id == maybe.id }
                if keep { me.facts.insert(maybe, at: me.facts.firstIndex { !$0.isPinned } ?? me.facts.endIndex) }
            })
    }

    /// 본체가 카드와 알림을 적는 언어.
    public func set(language: Language) { act(API.set(language: language)) }
}
