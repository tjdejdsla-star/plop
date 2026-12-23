import Foundation
import Observation
import PlopData

/// 바뀐 것을 살펴보는 화면들이 볼 때 가져오는 것.
extension Work {
    public func pulls(job: Int) -> Shelf<[Pull]> { nudges.shared(wire, API.pulls(job: job), on: ["done"]) }
    /// 원본과 부딪히는 자리.
    public func overlap(job: Int) -> Shelf<Overlap> { nudges.shared(wire, API.overlap(job: job), on: ["done"]) }
    public func commits(job: Int) -> Shelf<[Commits]> { nudges.shared(wire, API.commits(job: job), on: ["done"]) }
    public func notes(job: Int) -> Shelf<[LineNote]> { nudges.shared(wire, API.notes(job: job), on: ["done"]) }
    public func remarks(job: Int) -> Shelf<[Remark]> { nudges.shared(wire, API.remarks(job: job), on: ["done"]) }
    /// 실패한 검사의 까닭. 한 번 적은 것은 본체가 기억한다.
    public func whys(job: Int) -> Shelf<[PullWhy]> { nudges.shared(wire, API.whys(job: job), on: []) }
    public func draft(job: Int) -> Shelf<PullDraft> { nudges.shared(wire, API.draft(job: job), on: []) }
    public var gitHub: Shelf<GitHub> { nudges.shared(wire, API.gitHubHome, on: []) }
    public func issues(pulls: Bool) -> Shelf<[Issue]> { nudges.shared(wire, API.issues(pulls: pulls), on: []) }

    /// PR 화면이 보는 것을 다시 묻는다.
    func refreshPull(job: Int) {
        refresh(job: job)
        nudges.known(API.remarks(job: job).call).map { (shelf: Shelf<[Remark]>) in shelf.touch() }
        nudges.known(API.whys(job: job).call).map { (shelf: Shelf<[PullWhy]>) in shelf.touch() }
    }
}

extension Plop {
    /// 자리를 바꾼 뒤에 그 일을 보는 화면들을 새것으로 맞춘다.
    private func change(_ job: Int, _ call: Call, saying: String? = nil, _ covers: Cover...) {
        let fresh: () -> Void = { [weak self] in self?.work.refreshPull(job: job) }
        act(call, saying: saying, refresh: fresh) { echo in
            covers.forEach { $0(echo != nil) }
            if echo != nil { fresh() }
        }
    }

    // MARK: 바뀐 것

    /// 쉬운 말이 아직 없으면 적어 달라고 한다. `again` 이면 있어도 새로. 안 되면 조용히 둔다: 코드는 그대로 볼 수 있다.
    public func describe(job: Int, again: Bool = false) async {
        let shelf = work.changes(job: job)
        await shelf.settle()
        guard let now = shelf.value, !now.files.isEmpty, again || now.line == nil else { return }
        guard (try? await wire.tell(API.describe(job: job, again: again))) != nil else {
            if again { tell(say("설명을 받지 못했어요. 잠시 뒤 다시 해 주세요."), .fault) }
            return
        }
        await shelf.reload()
    }

    /// 바뀐 그림의 앞이나 뒤.
    public func picture(job: Int, site: String?, path: String, isBefore: Bool) -> Media? { API.picture(job: job, site: site, path: path, isBefore: isBefore) }

    /// 파일 하나나 그 안의 한 덩이만 되돌린다. 답에 다시 넣는 길이 들어 있어 알림에서 바로 되돌린다.
    public func undo(job: Int, file: String, spot: Taken.Spot? = nil) { change(job, API.undo(job: job, file: file, spot: spot)) }
    public func putBack(job: Int, _ taken: Taken) {
        change(job, API.putBack(job: job, taken), work.changes(job: job).cover { $0.taken.removeAll { $0.id == taken.id } })
    }

    // MARK: 줄 메모

    public func note(job: Int, path: String, line: Int, quote: String?, _ text: String) {
        let guess = LineNote(id: -Int(Date.now.timeIntervalSince1970 * 1000), path: path, line: line, quote: quote, text: text)
        act(API.note(job: job, path: path, line: line, quote: quote, text), work.notes(job: job).cover { $0.append(guess) })
    }
    public func change(job: Int, note: LineNote, _ text: String) {
        act(API.change(job: job, note: note, text), work.notes(job: job).cover { all in
            if let i = all.firstIndex(where: { $0.id == note.id }) { all[i].text = text }
        })
    }
    /// 바로 사라지고 7초 동안 되돌릴 수 있다.
    public func drop(job: Int, note: LineNote) {
        later(say("메모를 지웠어요"), API.drop(job: job, note: note.id), work.notes(job: job).cover { $0.removeAll { $0.id == note.id } })
    }
    /// 모아 둔 메모를 그 일에 이어서 시킨다.
    public func sendNotes(job: Int) {
        act(API.sendNotes(job: job), saying: say("메모대로 고쳐 달라고 했어요")) { [weak self] in if $0 != nil { self?.work.notes(job: job).touch() } }
    }

    // MARK: 합치기와 가지

    public func mergeBoth(job: Int) { change(job, API.mergeBoth(job: job), saying: say("둘 다 살려 합치고 있어요")) }
    public func resolve(job: Int, keepsOrigin: Bool) { change(job, API.resolve(job: job, keepsOrigin: keepsOrigin)) }
    public func rebase(job: Int, on branch: String) { change(job, API.rebase(job: job, on: branch), saying: say("\(branch)에 합칠게요")) }
    public func rename(job: Int, branch: String) { change(job, API.rename(job: job, branch: branch), saying: say("가지 이름을 바꿨어요")) }

    // MARK: PR

    /// 만들거나, 올린 뒤에 더 고친 것을 올린다. 된 때만 true.
    public func openPull(job: Int, title: String? = nil, text: String? = nil, isDraft: Bool = false, toParent: Bool? = nil) async -> Bool {
        let done = await act(API.openPull(job: job, title: title, text: text, isDraft: isDraft, toParent: toParent)).value
        if done { work.refreshPull(job: job) }
        return done
    }
    /// 합친다. 먼저 물을 것이 있으면 그 말을 돌려주고 아직 합치지 않는다.
    public func mergePull(job: Int, showsMail: Bool = false) async -> String? {
        guard let answer = await get(API.mergePull(job: job, showsMail: showsMail)) else { return nil }
        if let ask = answer.ask { return ask }
        tell(answer.line ?? say("PR을 합쳤어요"))
        work.refreshPull(job: job)
        return nil
    }
    public func revertPull(job: Int) { change(job, API.revertPull(job: job)) }
    public func closePull(job: Int) {
        act(API.closePull(job: job), saying: say("PR을 닫았어요"), undo: API.reopenPull(job: job), refresh: { [weak self] in self?.work.refreshPull(job: job) }) {
            [weak self] in if $0 != nil { self?.work.refreshPull(job: job) }
        }
    }
    public func reopenPull(job: Int) { change(job, API.reopenPull(job: job)) }
    public func readyPull(job: Int) { change(job, API.readyPull(job: job)) }
    public func fixPull(job: Int) { change(job, API.fixPull(job: job)) }
    public func rerunPull(job: Int) { change(job, API.rerunPull(job: job)) }
    public func editPull(job: Int, title: String, text: String) {
        change(job, API.editPull(job: job, title: title, text: text), work.pulls(job: job).cover { all in
            for i in all.indices { (all[i].title, all[i].text) = (title, text) }
        })
    }
    public func setPull(job: Int, merges: Bool? = nil, fixes: Bool? = nil) {
        act(API.setPull(job: job, merges: merges, fixes: fixes), work.pulls(job: job).cover { all in
            for i in all.indices { (all[i].merges, all[i].fixes) = (merges ?? all[i].merges, fixes ?? all[i].fixes) }
        })
    }
    public func take(job: Int, remarks: [Remark]) {
        let ids = Set(remarks.map(\.id))
        change(job, API.take(job: job, remarks: Array(ids)), work.remarks(job: job).cover { all in
            for i in all.indices where ids.contains(all[i].id) { all[i].isTaken = true }
        })
    }
    public func comment(job: Int, _ text: String, on remark: Remark? = nil) { change(job, API.comment(job: job, text, parent: remark?.number)) }

    // MARK: GitHub

    public func signInGitHub() async -> LoginCode? { await get(API.signInGitHub) }
    public func installGitHub() { act(API.installGitHub) { [weak self] (echo: Echo?) in if echo != nil { self?.work.gitHub.refresh() } } }
    public func signOutGitHub() { act(API.signOutGitHub) { [weak self] (echo: Echo?) in if echo != nil { self?.work.gitHub.refresh() } } }
}

/// 다 본 파일. 이 기기에서만 기억한다.
@Observable public final class Looked {
    public static let shared = Looked()
    private static let key = "review.looked", most = 60
    private var all: [String: [String]]
    /// 요즘 본 일의 차례. 오래된 것부터 잊는다.
    @ObservationIgnored private var order: [String]

    private init() {
        let kept = UserDefaults.standard.dictionary(forKey: Self.key) as? [String: [String]] ?? [:]
        all = kept
        // 일의 번호는 뒤의 것이 크다
        order = kept.keys.sorted { (Int($0) ?? 0) < (Int($1) ?? 0) }
    }

    public func has(_ file: String, job: Int) -> Bool { all[String(job)]?.contains(file) ?? false }
    public func count(job: Int, of files: [String]) -> Int { files.count { has($0, job: job) } }

    public func set(_ file: String, job: Int, _ on: Bool) {
        let job = String(job)
        var files = all[job] ?? []
        files.removeAll { $0 == file }
        if on { files.append(file) }
        all[job] = files.isEmpty ? nil : files
        order.removeAll { $0 == job }
        order.append(job)
        while order.count > Self.most { all[order.removeFirst()] = nil }
        UserDefaults.standard.set(all, forKey: Self.key)
    }
}
