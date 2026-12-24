import PlopData
import PlopDesign
import PlopStore
import PlopWater
import SwiftUI

/// 물방울과 그 아래의 줄, 쓰는 칸.
struct HomeStage: View {
    let plop: Plop
    let water: WaterDirector
    /// 내 차례를 옆 칸이 보여 준다. 그러면 여기에는 하는 중인 것만 놓는다.
    let hasSide: Bool
    @State private var rows: HomeRows
    /// 아이폰의 줄. 맡긴 일이 온 차례로 놓인다.
    @State private var jobs: HomeJobs
    @State private var piles = HomePiles()
    /// 이 창에 놓을 줄 수.
    @State private var most = Taste.isMac ? 6 : 4
    @State private var telling: HomeTelling
    /// 어디까지 봤나. 지난 대화에서 읽은 것도 여기에 적힌다.
    @AppStorage private var seen: Int?
    /// 여기서 보낸 말들. 이 말의 답만 물방울이 바로 내쉰다.
    @State private var asked: [String] = []
    /// 쓰이는 중에 내쉰 답. 다 쓰일 때까지 늘어난 글을 물방울에 알린다.
    @State private var growing: Int?
    /// 다른 데서 온 답을 아직 듣지 않았다.
    @State private var isFresh = false
    @State private var rowsHeight: CGFloat?
    @State private var answerHeight: CGFloat = 0
    /// 그 자리에서 답할 카드를 펼친 줄.
    @State private var opened: Int?
    @State private var isShown = false
    /// 한 번 나갔다 돌아왔다.
    @State private var hasLeft = false
    @Environment(\.go) private var go
    @Environment(\.isAside) private var isAside

    init(plop: Plop, water: WaterDirector, hasSide: Bool) {
        self.plop = plop
        self.water = water
        self.hasSide = hasSide
        _rows = State(initialValue: Self.rows(plop, hasSide, Taste.isMac ? 6 : 4))
        _jobs = State(initialValue: Self.jobs(plop))
        _telling = State(initialValue: HomeTelling(seen: UserDefaults.standard.object(forKey: HomeTelling.key(plop)) as? Int))
        _seen = AppStorage(HomeTelling.key(plop))
    }

    var body: some View {
        WaterStage(water, paper: Tone.page) {
            GeometryReader { space in
                if Taste.isMac {
                    stage(HomeFit(height: space.size.height, largest: largest(space.size), rows: wanted, answer: answerHeight), space.size)
                        .onChange(of: room(space.size), initial: true) { most = $1 }
                } else {
                    phone(space.size, dock: space.safeAreaInsets.bottom)
                }
            }
            // 아이폰의 줄은 쓰는 칸과 아래 탭 밑으로 비치며 지나간다
            .bottomBar(on: Taste.isMac ? nil : .clear) { bar }
        }
        .background(Tone.page)
        .homeTop(plop, isFresh: isFresh)
        .environment(\.go, Go(leaving))
        .onAppear(perform: appear)
        .onDisappear {
            (isShown, hasLeft) = (false, true)
            water.leave()
        }
        .onChange(of: isAside) { if isAside { water.leave() } else if isShown { water.appear() } }
        .onChange(of: Self.rows(plop, hasSide, most)) { rows = $1 }
        .onChange(of: Self.jobs(plop)) { jobs = $1 }
        .onChange(of: going) { water.working(going) }
        .onChange(of: isAnswering) { water.isThinking = isAnswering }
        .onChange(of: plop.work.count > 0) { water.isAsking = plop.work.count > 0 }
        .onChange(of: Said(plop.home.answer)) { tell() }
        .onChange(of: water.answer) { _, id in seat(id) }
        .onChange(of: seen) { read() }
    }

    // MARK: 놓기

    private func stage(_ fit: HomeFit, _ size: CGSize) -> some View {
        HomeColumn(fit) { answer(fit.answerMost) } lines: { lines }
            .frame(width: size.width, height: size.height, alignment: .top)
            // 창을 끌 때는 바로 따라가고, 답과 줄이 드나들 때만 미끄러진다
            .animation(Self.slide, value: Cause(answer: answerHeight, rows: rows.shown.map(\.id), opened: opened, isTucked: isTucked))
    }

    private struct Cause: Equatable { let answer: CGFloat, rows: [Int], opened: Int?, isTucked: Bool }
    private static let slide = Animation.spring(response: 0.52, dampingFraction: 0.88)

    private func phone(_ size: CGSize, dock: CGFloat) -> some View {
        let rows = jobs.rows(piles.open).map(\.id)
        let fit = HomeFit(phone: .init(size: size, dock: dock, lines: rows.count, hasPill: hasPill, isOpen: piles.open != nil, isTyping: isTucked, answer: answerHeight))
        return HomeColumn(fit) { answer(fit.answerMost) } lines: {
            VStack(spacing: 0) {
                if hasPill { HomePill(count: plop.work.count) { go(.turns) }.padding(.bottom, Space.large).transition(.opacity) }
                HomeJobList(jobs: jobs, piles: piles, dock: dock, isQuiet: answerHeight > 0 || isTucked) { await plop.threads.bench.reload() }
            }
            // 글을 쓰기 시작하면 줄은 그 자리에서 바로 옅어지고, 마치면 물방울이 돌아온 뒤에 나타난다
            .opacity(isTucked ? 0 : 1)
            .animation(isTucked ? .easeOut(duration: 0.055) : .easeOut(duration: 0.18).delay(0.17), value: isTucked)
            .allowsHitTesting(!isTucked)
            .accessibilityHidden(isTucked)
        }
        .frame(width: size.width, height: size.height, alignment: .top)
        .animation(Self.slide, value: answerHeight)
        .animation(.smooth(duration: 0.26), value: isTucked)
        .animation(HomePiles.spring, value: rows)
    }

    private func answer(_ most: CGFloat) -> some View {
        WaterAnswer { id in HomeSay(plop.home.talk(id), most: most) }
            .onGeometryChange(for: CGFloat.self, of: \.size.height) { answerHeight = water.answer == nil ? 0 : $0 }
            .frame(maxWidth: 600)
            .padding(.horizontal, Space.side)
    }

    private var lines: some View {
        ScrollView {
            VStack(spacing: 0) {
                if hasPill { HomePill(count: plop.work.count) { go(.turns) }.padding(.bottom, Space.medium) }
                ForEach(rows.shown) { row in
                    HomeLine(row: row, isOpen: opened == row.id) { press(row) }
                        .transition(.opacity)
                    if opened == row.id, let turn = row.turn { TurnCard(turn, .head).padding(.vertical, Space.small) }
                }
                if rows.more > 0 {
                    WordButton(say("\(rows.more)개 더"), .next, step: .sub) { go(.bench) }.padding(.top, Space.tight)
                }
            }
            .padding(.bottom, Space.medium)
            .frame(maxWidth: Extent.home)
            .padding(.horizontal, Space.small)
            .frame(maxWidth: .infinity)
            .onGeometryChange(for: CGFloat.self, of: \.size.height) { rowsHeight = $0 }
        }
        .scrollBounceBehavior(.basedOnSize)
        .scrollIndicators(.never)
    }

    private var bar: some View {
        VStack(spacing: Space.small) {
            if Taste.isMac, isFirstDay { HomeStarters(pen: pen) }
            HomeNotes(plop: plop)
            WriteBar(.home) { sent($0) }
        }
        .animation(Move.small, value: isFirstDay)
    }

    // MARK: 무엇을

    private var pen: Pen { plop.pens[.home] }
    private static func rows(_ plop: Plop, _ hasSide: Bool, _ most: Int) -> HomeRows {
        HomeRows(running: plop.threads.running, turns: hasSide ? [] : plop.work.turns, most: most)
    }
    private static func jobs(_ plop: Plop) -> HomeJobs { HomeJobs(plop.work.jobs, isPaused: plop.work.isPaused) }
    /// 작은 방울이 앉을 줄.
    private var going: [Int] { Taste.isMac ? rows.going : jobs.going }
    private var hasPill: Bool { !hasSide && plop.work.count > 0 }
    /// 아이폰에서 글자판이 올라와 있는 동안 줄은 비켜 있다.
    private var isTucked: Bool { !Taste.isMac && pen.isTyping }
    private var isAnswering: Bool { plop.home.isThinking || plop.home.answer?.isDone == false }
    private var isFirstDay: Bool { plop.reach == .live && plop.isTold && plop.home.rows.isEmpty && rows.shown.isEmpty && pen.isEmpty }

    /// 줄이 다 보이려면 드는 높이. 처음 한 장은 어림한다.
    private var wanted: CGFloat {
        guard hasPill || !rows.shown.isEmpty else { return 0 }
        return rowsHeight ?? CGFloat(rows.shown.count) * Extent.rowTall + (hasPill ? 58 : 0) + Space.medium
    }

    private func room(_ size: CGSize) -> Int {
        // 알약, "N개 더", 아래의 숨
        HomeFit.most(height: size.height, largest: largest(size), row: Extent.rowTall, others: (hasPill ? 58 : 0) + 44 + Space.medium)
    }

    private func largest(_ size: CGSize) -> CGFloat {
        min(80, max(56, size.height * 0.12))
    }

    private struct Said: Equatable {
        let id: Int?, isDone: Bool, size: Int
        init(_ talk: Talk?) { (id, isDone, size) = (talk?.id, talk?.isDone ?? false, talk?.text.utf8.count ?? 0) }
    }

    // MARK: 물방울에게

    private func appear() {
        isShown = true
        water.sound = Taste.sound()
        water.touches = Taste.touches
        water.isAsking = plop.work.count > 0
        water.isThinking = isAnswering
        if !Taste.isMac { water.seatRadius = HomeDrop.one }
        water.working(going)
        tell()
        Task {
            // 돌아올 때는 화면이 옆에서 미끄러져 들어온다. 물방울은 다 들어온 뒤에 제자리에서 맺힌다
            if hasLeft, !Taste.isMac { try? await Task.sleep(for: .milliseconds(350)) }
            if isShown, !isAside { water.appear() }
        }
    }

    private func sent(_ line: Line) {
        asked.append(line.id)
        water.sent(line.text)
    }

    /// 답을 물방울에 넘긴다. 여기서 물은 말의 답은 쓰이기 시작할 때부터 내쉬어 말풍선이 글을 따라 자란다.
    private func tell() {
        follow()
        guard let talk = plop.home.answer, !talk.text.isEmpty else { return }
        let mine = asked.first { plop.reply(to: $0)?.id == talk.id }
        guard talk.isDone || mine != nil else { return }
        // 다른 데서 물은 말의 답을 받지 못한 것까지 품고 기다릴 까닭은 없다
        if mine == nil, talk.hasFailed { return hold() }
        guard let way = telling.hear(talk.id, isMine: mine != nil) else { hold(); return keep() }
        asked.removeAll { $0 == mine }
        isFresh = way == .keep
        water.answer(talk.text, id: talk.id, waits: isFresh, isGrowing: !talk.isDone)
        growing = talk.isDone ? nil : talk.id
        keep()
    }

    /// 쓰이던 답이 말로 끝나지 않고 일이 되기도 한다. 그때도 거기서 그쳐야 말풍선이 언제까지나 남지 않는다.
    private func follow() {
        guard let id = growing else { return }
        let talk = plop.home.talk(id), isDone = talk?.isDone ?? true
        water.grow(talk?.text ?? "", id: id, isDone: isDone)
        if isDone { growing = nil }
    }

    /// 이미 들은 답도 도로 품는다. 물방울을 누르면 언제나 최근 대화가 나오고, 다시 누르면 삼킨다.
    private func hold() {
        guard water.answer == nil, let talk = plop.home.heard else { return }
        water.answer(talk.text, id: talk.id, waits: true)
    }

    private func seat(_ id: Int?) {
        guard let id else {
            answerHeight = 0
            return hold()
        }
        isFresh = false
        telling.see(id)
        keep()
    }

    private func keep() { if seen != telling.seen { seen = telling.seen } }

    /// 지난 대화에서 이미 읽은 답은 새 답이 아니다.
    private func read() {
        guard let seen, seen > telling.seen ?? 0 else { return }
        telling.see(seen)
        isFresh = false
    }

    // MARK: 누르기

    private func press(_ row: HomeRow) {
        guard let turn = row.turn, Taste.isMac || turn.thread == nil else { return go(.thread(row.id)) }
        if Taste.isMac { opened = opened == row.id ? nil : row.id } else { go(.turns) }
    }

    /// 화면이 옆으로 넘어가기 전에 물방울이 제자리에서 스러진다. 넘어가지 않고 옆 칸에 펼쳐졌으면 다시 나타난다.
    private func leaving(_ place: Place) {
        water.leave()
        go(place)
        Task {
            try? await Task.sleep(for: .milliseconds(700))
            if isShown, !isAside { water.appear() }
        }
    }
}

public extension EnvironmentValues {
    /// 이 화면이 옆으로 밀려나는 중이거나 밀려나 있다. 서랍을 열거나 탭을 밀 때 앱의 틀이 알린다. 물방울은 끌려가지 않고 제자리에서 스러진다.
    @Entry var isAside = false
    /// 첫 화면을 갈 때마다 새로 만드는 틀이 물방울을 대신 쥐고 있을 때. 그러면 잠깐 다녀와도 처음처럼 오래 맺히지 않는다.
    @Entry var homeWater: WaterDirector?
}
