import Foundation
import Observation
import PlopData

/// 어디에 쓰는 말인가.
public nonisolated enum Target: Hashable, Sendable {
    /// 첫 화면. 어디로 갈지는 plop 이 정한다.
    case home
    case thread(Int)
    /// 새 스레드의 첫 말. 프로젝트를 정해 두었으면 그 이름.
    case new(project: String? = nil)
    case room(String)
    /// 그 일이나 결과에 대해서.
    case job(Int)
    case memo(Int)
}

extension Plop {
    /// 어느 일에 대한 말을 쓰는 칸에 적어 넣는다. 스레드에서 한 일이면 그 스레드의 칸이다.
    public func jot(_ words: String, about job: Int) {
        let thread = work.page(job: job).value?.thread
        pens[thread.map(Target.thread) ?? .job(job)].put(words)
    }
}

/// 쓰는 칸들에 든 것. 화면이 사라져도 쓰던 것은 남고, 다른 화면이 글을 넣어 줄 수 있다.
///
///     plop.pens[.thread(12)].put("사진을 더 밝게 해 줘")   // 글을 넣고 커서를 둔다
///     plop.pens[.thread(12)].cite("초대장 문구")          // 인용해 답하기
///     go(.thread(12))
public final class Pens {
    private var pens: [Target: Pen] = [:]

    init() {}

    public subscript(target: Target) -> Pen {
        if let pen = pens[target] { return pen }
        let pen = Pen(target)
        pens[target] = pen
        return pen
    }

    #if DEBUG
    /// 눌러 보는 도구가 처음 모습으로 되돌릴 때.
    public func forget() { pens = [:] }
    #endif
}

/// 여기까지의 흐름을 들고 새 스레드로 갈라지기. `job` 이 nil 이면 처음부터 지금까지.
public nonisolated struct Branching: Hashable, Sendable {
    public var job: Int?
    public init(after job: Int?) { self.job = job }
}

/// 쓰는 칸 하나에 든 것.
@Observable public final class Pen {
    public let target: Target
    public var text = ""
    /// 답하려는 말. 보낼 때 인용으로 앞에 붙는다.
    public var cited: String?
    /// 커서가 이 칸에 있나. 참으로 바꾸면 커서를 둔다.
    public var isTyping = false

    /// 이 대화에서 읽던 말. 맨 아래를 보고 있었으면 nil.
    @ObservationIgnored public var spot: String?

    public private(set) var files: [Attached] = []
    /// 줄이거나 받아쓰고 있는, 곧 붙을 것의 수.
    public private(set) var coming = 0
    /// 붙이지 못한 까닭. 붙인 것의 줄이 창으로 알린다.
    public var refusal: Attach.Refusal?
    /// 말에 `@` 로 적은 것들. 글에서 지우면 보내지 않는다.
    public private(set) var links: [Hit] = []
    /// 말이 가리킨 것을 찾아 붙였으면 무엇을 붙였는지.
    public private(set) var found: Lately?
    /// 이미 찾아본 말. 같은 말로 두 번 찾지 않는다.
    private var searched = ""
    public var mode = Line.Mode.auto
    /// 내가 고른 AI. 고르지 않았으면 plop 이 정한다.
    public var seat: Engines.Seat?
    /// 같은 일을 따로 맡겨 견줄 AI 들. 둘 이상이면 `seat` 대신 이것을 쓴다.
    public var rivals: [Engines.Seat] = []
    /// 견주는 데 드는 사용량은 AI 의 수만큼이다. 본체도 넷까지만 받는다.
    public nonisolated static let mostRivals = 4
    /// 일을 할 다른 컴퓨터. nil 이면 여기.
    public var mac: String?
    /// 이번 말에만 쓰는 권한. nil 이면 스레드나 프로젝트에 정해 둔 것.
    public var level: Level?
    public var project: String?
    /// 프로젝트의 방에서 나눠 맡길 스레드들. 비면 방 전체에 하는 말이다.
    public var targets: [Aim] = []
    /// 스레드에 쓰는 칸이지만 이 프로젝트의 방으로 보낸다.
    public var whole: String?
    public var folder: WorkFolder?
    public var start: Start?
    /// 하던 일에 바로 끼워 넣을 말인가. 아니면 끝난 뒤에 이어서 한다.
    public var isNow = false
    /// 쓰는 칸 밖(넓힌 창, 보낼 내용)에서 보내기를 누른 횟수. 쓰는 칸이 듣고 보낸다.
    public private(set) var asked = 0
    /// 이 스레드에서 갈라 새 스레드로 보낼 말이면, 어느 일까지 들고 갈지.
    public var branch: Branching?

    init(_ target: Target) {
        self.target = target
        if case .new(let project) = target { self.project = project }
    }

    public var isEmpty: Bool { files.isEmpty && text.allSatisfy(\.isWhitespace) && !isAllSaid }
    /// 스레드마다 할 말이 따로 있어 함께 할 말이 없어도 된다.
    private var isAllSaid: Bool { !targets.isEmpty && targets.allSatisfy(\.isFull) }
    /// 지금 보낼 수 있나. 붙일 것을 준비하는 동안 보내면 그것이 빠진다.
    public var isReady: Bool { !isEmpty && coming == 0 }

    /// 쓰는 칸에게 보내 달라고 한다.
    public func ask() { asked += 1 }

    /// 글을 넣고 커서를 둔다. 쓰던 글이 있으면 그 뒤에 잇는다.
    public func put(_ words: String) {
        text = text.isEmpty ? words : "\(text)\n\(words)"
        isTyping = true
    }

    /// 이 말에 답한다.
    public func cite(_ words: String) {
        let line = words.split(whereSeparator: \.isWhitespace).joined(separator: " ")
        guard !line.isEmpty else { return }
        cited = line.count > 90 ? line.prefix(88) + "…" : line
        isTyping = true
    }

    /// 보내지 못한 말을 쓰는 칸으로 되돌린다. 쓰던 것이 있으면 섞지 않고 그대로 둔다.
    public func restore(_ line: Line) -> Bool {
        isTyping = true
        guard isEmpty else { return false }
        (cited, text) = Item.Said.parts(line.text)
        files = line.files.map { Attached(id: UUID(), file: $0, thumb: Attach.thumb($0)) }
        (mode, folder, level) = (line.mode, line.folder, line.level.flatMap(Level.init))
        return true
    }

    // MARK: 붙이기

    /// 더 붙일 수 있는 개수.
    public var room: Int { max(0, Attach.most - files.count - coming) }

    /// 차례로 준비해 붙인다. 못 붙이는 것이 있으면 까닭을 남기고 나머지는 잇는다.
    public func attach(_ all: [() async throws(Attach.Refusal) -> Attached]) {
        let batch = all.prefix(room)
        if batch.count < all.count { refusal = .tooMany }
        coming += batch.count
        Task {
            for one in batch {
                do throws(Attach.Refusal) {
                    try add(await one())
                } catch {
                    refusal = error
                }
                coming -= 1
            }
        }
    }

    func add(_ new: Attached) throws(Attach.Refusal) {
        guard files.count < Attach.most else { throw .tooMany }
        guard files.reduce(new.file.data.count, { $0 + $1.file.data.count }) <= Attach.all else { throw .tooMuch }
        files.append(new)
    }

    /// 붙인 것을 앞뒤로 한 칸 옮긴다.
    public func shift(_ id: Attached.ID, by step: Int) {
        guard let i = files.firstIndex(where: { $0.id == id }), files.indices.contains(i + step) else { return }
        files.swapAt(i, i + step)
    }

    public func detach(_ id: Attached.ID) { files.removeAll { $0.id == id } }

    #if os(iOS)
    /// 쓴 말이 요즘 찍은 그림을 가리키면 무엇인지. 이미 찾아봤거나 붙일 자리가 없으면 nil.
    public var pointing: Lately? { searched == text || room == 0 || files.contains(where: \.isFound) ? nil : Lately(text) }

    /// 말이 가리킨 그림을 찾아 붙인다. 붙인 것이 있으면 참: 보고 나서 한 번 더 눌러 보내게 한다.
    public func gather(_ lately: Lately) async -> Bool {
        searched = text
        coming += 1
        let got = await lately.find(most: room + 1)
        coming -= 1
        guard let got else {
            refusal = .shut
            return false
        }
        for one in got { try? add(one) }
        found = lately
        return !got.isEmpty
    }
    #endif

    /// 글의 끝에 적던 `@낱말` 이나 `/낱말` 을 고른 것으로 바꾼다.
    public func choose(_ hit: Hit, for word: Substring) {
        if let insert = hit.insert {
            text = insert
        } else {
            text = "\(text.dropLast(word.count))@\(hit.title) "
            if !links.contains(hit) { links.append(hit) }
        }
        isTyping = true
    }

    public func link(_ hit: Hit) {
        if !text.isEmpty, text.last?.isWhitespace == false { text += " " }
        text += "@\(hit.title) "
        if !links.contains(hit) { links.append(hit) }
        isTyping = true
    }

    // MARK: 보내기

    /// 보낼 한 줄로 만들고 칸을 비운다. 보낼 것이 없으면 nil. `job` 을 주면 하던 그 일을 바뀐 말대로 하게 한다.
    public func take(changing job: Int? = nil) -> Line? {
        let said = text.trimmingCharacters(in: .whitespacesAndNewlines)
        guard isReady else { return nil }
        var line = Line(cited.map { "> \($0)\n\n\(said)" } ?? said, mode: mode, files: files.map(\.file), project: project)
        line.engine = seat?.engine
        line.model = seat?.model
        line.effort = seat?.effort
        if rivals.count > 1 { line.race = rivals.map(\.key) }
        line.mac = mac
        line.level = level?.rawValue
        line.folder = folder
        line.start = start?.id
        line.change = job
        line.refs = links.filter { said.contains("@\($0.title)") }.compactMap(\.ref)
        aim(&line)
        clear()
        return line
    }

    private func aim(_ line: inout Line) {
        switch target {
        case .home: break
        case .new: line.isNew = true
        case .thread(let id): if let whole { line.project = whole } else { line.thread = id }
        case .room(let name): line.project = name
        case .job(let id): line.job = id
        case .memo(let id): line.refs.append(.memo(id))
        }
        if !targets.isEmpty { line.targets = targets }
    }

    /// 이번 말에만 듣는 것은 비우고, 누가 하는지는 다음 말에도 이어 쓴다. 권한이 남으면 한 번 넓힌 것이 모르는 새 이어진다.
    private func clear() {
        text = ""
        cited = nil
        files = []
        links = []
        (found, searched) = (nil, "")
        mode = .auto
        folder = nil
        level = nil
        start = nil
        branch = nil
        rivals = []
        mac = nil
        targets = []
        whole = nil
        isNow = false
        if case .home = target { project = nil }
    }
}
