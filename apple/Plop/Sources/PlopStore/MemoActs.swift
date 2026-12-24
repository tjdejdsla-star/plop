import Foundation
import PlopData

extension Plop {
    // MARK: 메모 여러 개

    /// 보관한다. 7초 동안 되돌릴 수 있다.
    public func fold(memos ids: [Int]) {
        put(ids, .fold, ids.count == 1 ? say("보관했어요") : say("메모 \(ids.count)개를 보관했어요")) { page in
            for i in page.items.indices where ids.contains(page.items[i].id) { page.items[i].state = .folded }
        }
    }

    public func delete(memos ids: [Int]) {
        put(ids, .delete, ids.count == 1 ? say("지웠어요") : say("메모 \(ids.count)개를 지웠어요")) { page in
            page.items.removeAll { ids.contains($0.id) }
        }
    }

    public func clearFoldedMemos() {
        later(say("보관한 메모를 모두 지웠어요"), API.clearFolded, memos.page.cover { page in page.items.removeAll { $0.state == .folded } })
    }

    private func put(_ ids: [Int], _ act: API.MemoAct, _ text: String, _ edit: @escaping (inout MemoPage) -> Void) {
        guard let first = ids.first else { return }
        let open = ids.map { memos.cover($0) { if act == .fold { $0.state = .folded } } }
        let page = memos.page.cover(edit)
        later(text, API.memo(first, act), and: ids.dropFirst().map { API.memo($0, act) }) { keeps in
            page(keeps)
            open.forEach { $0(keeps) }
        }
    }

    // MARK: 메모 하나

    /// 이름이나 글을 고친다. 바뀐 것만 보낸다. 닿지 않았으면 거짓이고 까닭은 알림으로 뜬다.
    public func edit(memo: Int, name: String?, words: String?) async -> Bool {
        let edit = { (memo: inout Memo) in
            if let name { memo.title = name }
            if let words { (memo.note, memo.said) = (words, words) }
        }
        let page = memos.page.cover { page in
            if let i = page.items.firstIndex(where: { $0.id == memo }) { edit(&page.items[i]) }
        }
        let open = memos.cover(memo, edit)
        let isDone = await act(API.edit(memo: memo, name: name, words: words), isSeen: true) { echo in
            page(echo != nil)
            open(echo != nil)
        }.value
        if isDone { tell(say("고쳤어요")) }
        return isDone
    }

    public func set(project: String?, memo: Int) { change(memo, API.set(project: project, memo: memo)) { $0.project = project } }

    /// 그때 다시 알려 준다. 본체는 내일 아침으로만 걸 수 있어, 다른 때면 걸린 알림의 때를 바로 고친다.
    public func remind(memo: Int, at date: Date) {
        Task {
            guard let new = await get(API.remind(memo: memo, "")) else { return }
            memos.arrive(new)
            guard let reminder = new.reminder, let booking = reminder.booking else { return }
            _ = await get(API.edit(booking: booking, API.BookingForm(reminder.text, when: API.words(for: date))))
        }
    }

    /// 메모에 말이나 파일을 덧붙인다. plop 이 읽고 답한다. 닿지 않았으면 거짓.
    @discardableResult public func add(words: String, files: [Line.Attachment] = [], to memo: Int) async -> Bool {
        guard let new = await get(API.say(memo: memo, words, files: files)) else { return false }
        memos.arrive(new)
        return true
    }

    // MARK: 찾아 온 것

    /// 지금 더 찾아본다.
    public func findTips() { act(API.moreTips, saying: Self.onMac(say("찾아볼게요. 찾으면 여기에 두어요")), isSeen: Self.onMac("") != nil) { [cover = memos.tips.cover { $0.isBusy = true }] in cover($0 != nil) } }

    public func keep(tip: Tip) {
        let cover = memos.tips.cover { page in
            page.fresh.removeAll { $0.id == tip.id }
            page.hidden.removeAll { $0.id == tip.id }
            page.kept.insert(tip, at: 0)
        }
        act(API.tip(tip.id, .keep), saying: say("메모에 담았어요")) { cover($0 != nil) }
    }

    /// 관심 없다고 넘긴다. 되돌리는 자리가 화면 아래에 늘 있어 따로 묻지 않는다.
    public func hide(tip: Tip) {
        later(Self.onMac(say("덜 찾아올게요")) ?? say("관심 없음으로 넘겼어요"), API.tip(tip.id, .hide), memos.tips.cover { page in
            page.fresh.removeAll { $0.id == tip.id }
            page.kept.removeAll { $0.id == tip.id }
            page.hidden.insert(tip, at: 0)
        })
    }

    public func unhide(tip: Tip) {
        let cover = memos.tips.cover { page in
            page.hidden.removeAll { $0.id == tip.id }
            page.fresh.insert(tip, at: 0)
        }
        act(API.tip(tip.id, .unhide), saying: say("되돌렸어요")) { cover($0 != nil) }
    }
}
