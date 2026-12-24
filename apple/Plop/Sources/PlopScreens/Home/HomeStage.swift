import PlopData
import PlopDesign
import PlopStore
import PlopWater
import SwiftUI

/// 물방울과 그 아래의 줄, 쓰는 칸.
struct HomeStage: View {
    let plop: Plop
    let water: WaterDirector
    /// Mac 의 줄. 하는 중인 스레드만 놓는다: 내 차례는 옆 칸이 보여 준다.
    @State private var rows: HomeRows
    /// 아이폰의 줄. 맡긴 일이 온 차례로 놓인다.
    @State private var jobs: HomeJobs
    @State private var piles = HomePiles()
    @State private var telling: HomeTelling
    /// 어디까지 봤나. 지난 대화에서 읽은 것도 여기에 적힌다.
    @AppStorage private var seen: Int?
    /// 여기서 보낸 말들. 이 말의 답만 물방울이 바로 내쉰다.
    @State private var asked: [String] = []
    /// 쓰이는 중에 내쉰 답. 다 쓰일 때까지 늘어난 글을 물방울에 알린다.
    @State private var growing: Int?
    /// 다른 데서 온 답을 아직 듣지 않았다.
    @State private var isFresh = false
    @State private var answerHeight: CGFloat = 0
    /// Mac 에서 쓰는 칸이 차지하는 높이.
    @State private var dock: CGFloat = 126
    @State private var isShown = false
    /// 한 번 나갔다 돌아왔다.
    @State private var hasLeft = false
    /// 본체에서 지금 있는 일을 다 받았다. 그 뒤에 생긴 일이 새 일이다.
    @State private var isKnown = false
    @Environment(\.go) private var go
    @Environment(\.isAside) private var isAside
    @Environment(\.isElsewhere) private var isElsewhere
    @Environment(\.isParting) private var isParting
    @Environment(\.scenePhase) private var scene

    init(plop: Plop, water: WaterDirector) {
        self.plop = plop
        self.water = water
        _rows = State(initialValue: HomeRows(plop))
        _jobs = State(initialValue: Self.jobs(plop))
        _telling = State(initialValue: HomeTelling(seen: UserDefaults.standard.object(forKey: HomeTelling.key(plop)) as? Int))
        _seen = AppStorage(HomeTelling.key(plop))
    }

    var body: some View {
        WaterStage(water, paper: Tone.page, light: isOff ? 0.35 : 1, isIn: !isElsewhere, isParting: isParting) {
            #if os(macOS)
            GeometryReader { space in desk(HomeRoom(size: space.size, dock: dock)) }
            #else
            GeometryReader { space in phone(space.size, dock: space.safeAreaInsets.bottom) }
                .overlay { HomeFoot() }
                // 줄은 쓰는 칸과 아래 탭 밑으로 비치며 지나간다
                .bottomBar(on: .clear) { bar }
            #endif
        }
        .background(Tone.page)
        .homeTop(plop, water, isFresh: isFresh)
        .environment(\.go, Go(leaving))
        .onAppear(perform: appear)
        .onDisappear {
            (isShown, hasLeft) = (false, true)
            water.leave()
            plop.sorting.seats = []
        }
        .onChange(of: seats) { plop.sorting.seats = seats }
        .onChange(of: scene) { if scene != .inactive { water.rest(scene == .background) } }
        .onChange(of: isTurned) { if isTurned { water.takeBack() } }
        .onChange(of: plop.sorting.failures) { if isShown { water.refuse() } }
        .onChange(of: [isAside, isElsewhere]) { was, now in
            // 다른 탭에서 돌아올 때는 화면이 밀려드는 동안 이미 제자리에 있다. 서랍이나 위의 화면이 걷히면 맺힌다
            if now[0] { water.leave() } else if isShown || was[1] { water.appear(atOnce: was[1]) }
        }
        .onChange(of: HomeRows(plop)) { rows = $1 }
        .onChange(of: Self.jobs(plop)) { old, new in
            jobs = new
            sit(new, from: old)
        }
        .onChange(of: piles.open) { sit(jobs, from: jobs) }
        .onChange(of: rows.going) { if Taste.isMac { water.working(rows.going, new: isKnown ? nil : []) } }
        .task(id: plop.isTold) {
            // 처음 받은 줄이 다 놓인 뒤부터. Mac 의 스레드 목록은 조금 늦게 온다
            try? await Task.sleep(for: .seconds(pick(1.5, 0.1)))
            if !Task.isCancelled { isKnown = plop.isTold }
        }
        .onChange(of: isAnswering) { water.isThinking = isAnswering }
        .onChange(of: plop.work.count > 0) { water.isAsking = plop.work.count > 0 }
        .onChange(of: Said(plop.home.answer)) { tell() }
        .onChange(of: water.answer) { _, id in seat(id) }
        .onChange(of: coming) { if coming == nil, water.answer == nil { answerHeight = 0 } }
        .onChange(of: seen) { read() }
    }

    // MARK: 놓기

    #if os(macOS)
    private func desk(_ room: HomeRoom) -> some View {
        let fit = HomeFit(room, rows: rows.shown.count, answer: answerHeight)
        return VStack(spacing: 0) {
            Spacer(minLength: 0)
            Group {
                if isOff {
                    VStack(spacing: 0) {
                        WaterHome(radius: min(room.drop, 174) * 0.42).padding(.top, room.above + min(room.drop, 174) * 0.04)
                        HomeOff(plop: plop).padding(.horizontal, 28).padding(.top, 30)
                    }
                    .transition(.opacity)
                } else {
                    HomeColumn(fit) { answer(fit.answerMost) } lines: { HomeDeskList(plop: plop, rows: rows, room: room) }.transition(.opacity)
                }
            }
            .frame(width: room.size.width, height: room.inner, alignment: .top)
            // 창을 끌 때는 바로 따라가고, 답과 줄이 드나들 때만 미끄러진다
            .animation(Self.slide, value: answerHeight)
            .animation(.easeOut(duration: 0.3), value: rows.shown.map(\.id))
            bar.environment(\.barMost, 750)
                .padding(.horizontal, room.side - Extent.barSide)
                .padding(.bottom, 7)
                .onGeometryChange(for: CGFloat.self, of: \.size.height) { dock = $0 }
                .standsLow()
            Spacer(minLength: 0)
        }
        .frame(width: room.size.width, height: room.size.height)
    }
    #endif

    private static let slide = Animation.spring(response: 0.52, dampingFraction: 0.88)

    private func phone(_ size: CGSize, dock: CGFloat) -> some View {
        let rows = jobs.rows(piles.open).map(\.id)
        let fit = HomeFit(phone: .init(size: size, dock: dock, lines: rows.count, hasPill: hasPill, isOpen: piles.open != nil, isTyping: isTucked, answer: answerHeight))
        return HomeColumn(fit) { answer(fit.answerMost) } lines: {
            VStack(spacing: 0) {
                if hasPill { HomePill(count: plop.work.count) { go(.turns) }.padding(.bottom, Space.large).transition(.opacity) }
                HomeJobList(plop: plop, jobs: jobs, piles: piles, dock: dock, isQuiet: answerHeight > 0 || isTucked) { await plop.threads.bench.reload() }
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
        HomeSaid(plop: plop, coming: coming, most: most)
            .onGeometryChange(for: CGFloat.self, of: \.size.height) { answerHeight = water.answer == nil && coming == nil ? 0 : $0 }
            .frame(maxWidth: 600)
            .padding(.horizontal, pick(28, Space.side))
    }

    private var bar: some View {
        // Mac 의 쓰는 칸은 위를 스스로 비운다
        VStack(spacing: pick(0, Space.small)) {
            if Taste.isMac, isFirstDay, Novel.first.isIn { HomeStarters(pen: pen) }
            HomeNotes(plop: plop, tellsState: !isOff)
            WriteBar(.home) { sent($0) }
                // 칸의 윗변에서 30 위에 가운데가 온다
                .overlay(alignment: .top) { if !Taste.isMac { OfferPill(plop: plop).offset(y: -51) } }
        }
        .animation(Move.small, value: isFirstDay)
    }

    // MARK: 무엇을

    /// Mac 에서 본체에 닿지 않는다. 남겨 둔 것이 있으면 잇는 동안에는 그것을 보인다.
    private var isOff: Bool { Taste.isMac && (plop.reach == .away || plop.reach == .joining && !plop.isTold && rows.shown.isEmpty) }
    private var pen: Pen { plop.pens[.home] }
    private static func jobs(_ plop: Plop) -> HomeJobs { HomeJobs(plop.work.jobs, isPaused: plop.work.isPaused) }
    private var hasPill: Bool { plop.work.count > 0 }
    /// 아이폰에서 글자판이 올라와 있는 동안 줄은 비켜 있다.
    private var isTucked: Bool { !Taste.isMac && pen.isTyping }
    private var isAnswering: Bool { plop.home.isThinking || plop.home.answer?.isDone == false }
    /// 여기서 물었고 아직 한 글자도 오지 않은 답. 일이 되면 바로 거둔다.
    private var coming: Int? {
        #if DEBUG
        if Trial.drop == "think" { return plop.home.answer?.id }
        #endif
        guard plop.home.isThinking, let talk = plop.home.answer, talk.isThinking, asked.contains(where: { plop.reply(to: $0)?.id == talk.id }) else { return nil }
        return talk.id
    }
    private var isFirstDay: Bool { plop.reach == .live && plop.isTold && plop.home.rows.isEmpty && rows.shown.isEmpty && pen.isEmpty }

    /// 바꾸기 단추를 놓을 데가 보이는 것들: 답과 일의 줄.
    private var seats: Set<Offer.Turn> {
        guard isShown, !isAside else { return [] }
        var seats: Set<Offer.Turn> = []
        if let talk = water.answer ?? coming { seats.insert(.work(talk: talk)) }
        if Taste.isMac {
            for row in rows.shown { if let job = row.job { seats.insert(.answer(job: job)) } }
        } else if !isTucked {
            for row in jobs.rows(piles.open) { if let job = row.job { seats.insert(.answer(job: job)) } }
        }
        return seats
    }
    /// 보이던 답이 일로 바뀌었다.
    private var isTurned: Bool { water.answer.flatMap { plop.home.talk($0) }?.isHanded == true }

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
        if Taste.isMac { water.working(rows.going) } else { sit(jobs, from: jobs) }
        plop.sorting.isSettled = { [water] in water.isSettled }
        tell()
        #if DEBUG
        if Trial.isTyping { pen.isTyping = true }
        Task {
            // 자료가 다 온 뒤라야 물방울에게 한 말이 덮이지 않는다
            try? await Task.sleep(for: .seconds(2))
            if Trial.drop == "think" { water.isThinking = true }
            if Trial.drop == "work" { water.isAsking = false }
        }
        #endif
        Task {
            // 돌아올 때는 화면이 옆에서 미끄러져 들어온다. 물방울은 다 들어온 뒤에 제자리에서 맺힌다
            let isFirst = !hasLeft
            if hasLeft, !Taste.isMac { try? await Task.sleep(for: .milliseconds(350)) }
            // 아이폰에서 처음 보일 때는 이미 제자리에 있다. 다른 탭이나 알림에서 시작해 이제 밀려드는 화면일 수도 있다
            if isShown, !isAside { water.appear(atOnce: isFirst && !Taste.isMac) }
        }
    }

    /// 아이폰의 줄마다 방울을 앉힌다. 새로 맡은 일의 방울만 물방울에서 갈라져 나오고, 끝난 일의 방울만 돌아간다.
    /// 켜고 처음 받은 일은 전부터 하던 것이라 제자리에 있다.
    private func sit(_ jobs: HomeJobs, from old: HomeJobs) {
        guard !Taste.isMac else { return }
        let ids = jobs.rows(piles.open).filter(\.isJob).map(\.id)
        let new = isKnown ? jobs.seats(of: jobs.all.subtracting(old.all), piles.open) : []
        let done = isKnown ? old.seats(of: old.all.subtracting(jobs.all), piles.open) : []
        water.working(ids, new: new, done: done, isRunning: jobs.isRunning)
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
        if mine == nil, talk.hasFailed { return }
        guard let way = telling.hear(talk.id, isMine: mine != nil) else {
            #if DEBUG
            if Trial.drop == "tell", water.answer == nil { water.answer(talk.text, id: talk.id, waits: false) }
            #endif
            return keep()
        }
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

    /// 보인 답은 다시 품지 않는다. 품은 답이 없을 때 물방울을 누르면 갈라지며 논다. 지난 답은 대화 기록에서 본다.
    private func seat(_ id: Int?) {
        guard let id else { return answerHeight = 0 }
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
        water.forget()
    }

    // MARK: 가기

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
    /// 아래 탭의 다른 화면을 골랐다. 위에 다른 화면이 덮인 것과는 다르다.
    @Entry var isElsewhere = false
    /// 아래 탭의 다른 것을 누르고 있다. 손을 떼면 떠나므로 물방울이 미리 옅어진다.
    @Entry var isParting = false
    /// 첫 화면을 갈 때마다 새로 만드는 틀이 물방울을 대신 쥐고 있을 때. 그러면 잠깐 다녀와도 처음처럼 오래 맺히지 않는다.
    @Entry var homeWater: WaterDirector?
    /// 화면 맨 아래의 둥근 띠(홈 표시줄)의 높이. 앱의 틀이 알린다.
    @Entry var screenFoot: CGFloat = 0
}
