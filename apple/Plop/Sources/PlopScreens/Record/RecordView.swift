import PlopData
import PlopDesign
import PlopStore
import SwiftUI

/// 대화 기록: 물방울과 오간 말이 이어져 있고, 아래 칸에서 이어서 말한다.
public struct RecordView: View {
    @Environment(Plop.self) private var plop
    @State private var book = RecordBook()
    @State private var place = ScrollPosition(idType: String.self)
    @State private var isFinding = false

    public init() {}

    public var body: some View {
        Leaf(say("대화 기록")) {
            RecordList(plop: plop, book: book, place: $place)
                .bottomBar { WriteBar(.home, say("plop 에게 말하기")) { _ in place.scrollTo(edge: .bottom) }.environment(\.isInTalk, true) }
                .topBar {
                    if isFinding {
                        Field($book.text, say("대화 기록에서 찾기"), .search, focus: $isFinding)
                            .frame(maxWidth: Extent.home)
                            .padding(.horizontal, Space.side)
                            .padding(.vertical, Space.small)
                            .transition(.opacity)
                    }
                }
        } tail: {
            if Novel.record.isIn {
                BarButton(.search, say("찾기"), keys: "⌘F") { find() }.keyboardShortcut("f")
                RecordFresh(plop: plop)
            }
        }
        .animation(Move.small, value: isFinding)
    }

    private func find() {
        isFinding.toggle()
        if !isFinding { book.text = "" }
    }
}

/// 앞의 이야기를 잊고 새로 시작한다.
struct RecordFresh: View {
    let plop: Plop

    var body: some View { BarButton(.write, say("새로 시작하기")) { RecordCuts.start(plop) }.disabled(plop.home.last == nil) }
}

/// 새로 시작한 자리. 본체가 줄로 적어 두지 않아서 기기에 남긴다.
enum RecordCuts {
    static func key(_ plop: Plop) -> String { "record.cuts.\(plop.id)" }
    static func add(_ id: Int, to words: String) -> String {
        let old = words.split(separator: ",").map(String.init)
        return (old.suffix(19) + [String(id)]).joined(separator: ",")
    }
    /// 앞의 이야기를 끊고 새 이야기로 들어간다.
    static func start(_ plop: Plop) {
        guard let last = plop.home.last else { return }
        UserDefaults.standard.set(add(last, to: UserDefaults.standard.string(forKey: key(plop)) ?? ""), forKey: key(plop))
        plop.newTalk()
        plop.remark(say("이제부터 새 이야기로 들어요"))
    }
    static func read(_ words: String) -> Set<Int> { Set(words.split(separator: ",").compactMap { Int($0) }) }
}

/// 말의 목록. 대화 기록 화면과 Mac 첫 화면의 옆 칸이 함께 쓴다.
struct RecordList: View {
    private let plop: Plop
    private let book: RecordBook
    @Binding private var place: ScrollPosition
    @AppStorage private var cuts: String
    /// 어디까지 읽었나. 여기서 읽은 답은 물방울이 또 품지 않는다.
    @AppStorage private var seen: Int?
    @State private var marked: Int?
    /// 앞의 말을 가져오는 중.
    @State private var isTurning = false

    init(plop: Plop, book: RecordBook, place: Binding<ScrollPosition>) {
        self.plop = plop
        self.book = book
        _place = place
        _cuts = AppStorage(wrappedValue: "", RecordCuts.key(plop))
        _seen = AppStorage(HomeTelling.key(plop))
    }

    var body: some View {
        list
            .toBottom($place, last: plop.home.unsent.last?.id ?? plop.home.last.map(RecordBook.id))
            .onChange(of: plop.home.rows, initial: true) { take() }
            .onChange(of: cuts) { take() }
    }

    @ViewBuilder private var list: some View {
        if book.isEmpty, plop.home.unsent.isEmpty {
            Glyph(.plop, 28)
                .foregroundStyle(Tone.faint)
                .padding(.top, 120)
                .frame(maxWidth: .infinity, maxHeight: .infinity, alignment: .top)
                .accessibilityElement()
                .accessibilityLabel(say("아직 나눈 말이 없어요"))
        } else if book.lines.isEmpty {
            Blank(say("찾은 말이 없어요"), .search) { older }.frame(maxWidth: .infinity, maxHeight: .infinity)
        } else {
            ScrollView { lines }.scrollIndicators(.hidden)
        }
    }

    private var lines: some View {
        LazyVStack(alignment: .leading, spacing: 0) {
            older.frame(maxWidth: .infinity).padding(.bottom, Space.small)
            ForEach(book.lines) { line in
                RecordLine(line: line, book: book, plop: plop, isMarked: marked.map(RecordBook.id) == line.id, find: find)
            }
            if book.text.isEmpty { ForEach(plop.home.unsent) { SendingBubble(sending: $0, plop: plop).padding(.top, RecordGap.same) } }
        }
        .scrollTargetLayout()
        .padding(.top, 10)
        .padding(.bottom, pick(18, 9))
        .talkWidth()
    }

    /// 본체는 최근 말 예순 개만 보내 준다. 그보다 앞의 것은 누를 때 가져온다.
    @ViewBuilder private var older: some View {
        if plop.home.hasOlder {
            GlassButton(isTurning ? say("가져오는 중") : say("더 오래된 말"), size: .small) { Task { await turnBack() } }.disabled(isTurning)
        }
    }

    /// 줄이 하나라도 늘 때까지 앞으로 넘긴다. 찾는 중이면 한 번에 스무 번까지 본다.
    private func turnBack() async {
        isTurning = true
        defer { isTurning = false }
        let before = book.lines.map(\.id)
        for _ in 0..<20 where plop.home.hasOlder && book.lines.count <= before.count && !Task.isCancelled {
            guard await plop.turnBackTalk() else { break }
            take()
        }
        stay(at: before)
    }

    /// 위에 줄이 늘어도 보던 자리에 머문다. 그냥 두면 목록이 맨 아래로 내려간다.
    private func stay(at before: [String]) {
        let now = Set(book.lines.map(\.id))
        guard book.lines.count > before.count, let top = before.first(where: now.contains) else { return }
        Task { place.scrollTo(id: top, anchor: .top) }
    }

    private func take() {
        book.take(plop.home.rows, cuts: RecordCuts.read(cuts))
        if let answer = plop.home.answer, answer.isDone, answer.id > seen ?? 0 { seen = answer.id }
    }

    private func find(_ talk: Int) {
        book.text = ""
        marked = talk
        // 줄이 놓인 다음에야 그 자리를 안다
        Task { place.scrollTo(id: RecordBook.id(talk), anchor: .center) }
    }
}

#Preview { NavigationStack { RecordView() }.furnished(by: .sample) }
