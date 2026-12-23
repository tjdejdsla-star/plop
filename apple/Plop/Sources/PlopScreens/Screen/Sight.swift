import Foundation
import Observation
import PlopData
import PlopStore

extension Far {
    /// 폰에서 보는 Mac 화면 하나: 잇고, 로그인하고, 끊기면 다시 잇는다.
    @Observable final class Sight {
        enum Phase: Equatable {
            case looking
            /// 처음 한 번, 잇기 앞의 안내
            case guide
            /// 암호를 묻는다. 까닭이 있으면 함께
            case login(String?)
            case joining(isAgain: Bool)
            case live
            case lost(Lost)
        }

        /// 이을 수 없는 까닭과 할 일.
        struct Lost: Equatable {
            var title: String
            var sub: String?
            var canRetry = true
        }

        enum Way: String { case pad, direct }

        private(set) var phase = Phase.looking
        private(set) var user = ""
        private(set) var parts: [CGRect] = []
        private(set) var hand: Hand?
        /// 잠깐 보이는 한마디
        private(set) var hint: String?
        /// 짜 맞추는 중인 글자
        private(set) var making = ""
        private(set) var isTyping = false
        var mods: Set<Mod> = []
        var part: Int? { didSet { if part != oldValue { glass?.show(part.map { parts[$0] }) } } }
        var way = Way(rawValue: UserDefaults.standard.string(forKey: "screen.way") ?? "") ?? .pad {
            didSet { UserDefaults.standard.set(way.rawValue, forKey: "screen.way") }
        }
        var quality = Quality(rawValue: UserDefaults.standard.string(forKey: "screen.quality") ?? "") ?? .sharp {
            didSet {
                UserDefaults.standard.set(quality.rawValue, forKey: "screen.quality")
                Task { [eye, quality] in await eye?.use(quality) }
            }
        }
        /// 그리는 유리. 화면에 붙을 때 스스로 적는다.
        @ObservationIgnored weak var glass: (any Pane)? {
            didSet {
                glass?.use(size, tiles.values.map { $0 })
                aim()
            }
        }

        @ObservationIgnored private let plop: Plop
        @ObservationIgnored private var login: Login?
        @ObservationIgnored private var isKeeping = false
        @ObservationIgnored private var state: ScreenState?
        @ObservationIgnored private var road: ScreenRoad?
        @ObservationIgnored private var eye: Eye?
        @ObservationIgnored private var going: Task<Void, Never>?
        @ObservationIgnored private var fading: Task<Void, Never>?
        @ObservationIgnored private var tiles: [Int: Tile] = [:]
        @ObservationIgnored private var size = CGSize.zero

        static let told = "screen.told"

        init(_ plop: Plop) { self.plop = plop }

        // MARK: 잇기

        /// 화면에 나왔다. 앞서 로그인했으면 그대로 다시 잇는다.
        func appear() async {
            guard phase != .live, going == nil else { return }
            if login != nil { return join() }
            await look()
        }

        func look() async {
            phase = .looking
            do {
                let state = try await plop.screen()
                self.state = state
                if user.isEmpty { user = state.user }
                if !state.isOn { return phase = .lost(Self.lost(.sharingOff)) }
                phase = UserDefaults.standard.bool(forKey: Self.told) ? .login(nil) : .guide
                if phase != .guide { await unlock() }
            } catch {
                phase = .lost(Self.lost(.fault(error)))
            }
        }

        func agree() {
            UserDefaults.standard.set(true, forKey: Self.told)
            phase = .login(nil)
            Task { await unlock() }
        }

        var hasKept: Bool { PassBox.has(plop.id) }

        /// 남겨 둔 암호가 있으면 Face ID 로 꺼내 바로 잇는다.
        func unlock() async {
            guard hasKept, let kept = await PassBox.open(plop.id, why: say("Mac 화면을 열어요")) else { return }
            enter(kept, keep: false)
        }

        func enter(_ login: Login, keep: Bool) {
            (self.login, user, isKeeping) = (login, login.user, keep)
            join()
        }

        private func join() {
            guard let login else { return }
            going?.cancel()
            going = Task { [weak self] in
                // 보던 화면이 끊기면 조금씩 더 쉬었다가 다시 잇는다. 처음부터 안 되는 것은 바로 까닭을 말한다
                let rests = [0, 0.4, 1.5, 4, 8]
                var turn = 0
                while let self, !Task.isCancelled {
                    phase = .joining(isAgain: !tiles.isEmpty)
                    if rests[turn] > 0 { try? await Task.sleep(for: .seconds(rests[turn])) }
                    guard !Task.isCancelled else { return }
                    let end = await run(login)
                    guard !Task.isCancelled else { return }
                    turn = end.wasLive ? 1 : turn + 1
                    guard end.canRetry, !tiles.isEmpty, turn < rests.count else {
                        (going, tiles, phase) = (nil, [:], end.phase)
                        return
                    }
                }
            }
        }

        private struct End {
            var phase: Phase
            var canRetry = false
            var wasLive = false

            init(_ phase: Phase, canRetry: Bool = false, wasLive: Bool = false) { (self.phase, self.canRetry, self.wasLive) = (phase, canRetry, wasLive) }
            init(_ lost: Lost) { self.init(.lost(lost)) }
        }

        /// 한 번 이어서 끊길 때까지.
        private func run(_ login: Login) async -> End {
            let road: ScreenRoad
            switch await plop.openScreen() {
            case .failure(let no):
                // 닿지 않은 것만 저절로 다시 해 본다. 안 된다는 답을 들었으면 사람이 정한다
                if case .fault = no { return End(.lost(Self.lost(no)), canRetry: true) }
                if no == .stopped || no == .notAllowed { self.login = nil }
                return End(Self.lost(no))
            case .success(let new): road = new
            }
            self.road = road
            let way = Road(chunks: road.chunks, send: { road.send($0) }, close: { road.close() })
            let eye = Eye(way, login, quality: quality) { [weak self] in await self?.hear($0, way) }
            self.eye = eye
            let why = await withTaskCancellationHandler { await eye.watch() } onCancel: { road.close() }
            let wasLive = phase == .live
            (self.eye, self.road, hand, mods) = (nil, nil, nil, [])
            switch why {
            case .wrongPassword:
                // 틀린 것을 거듭 대면 Mac 이 한동안 막는다. 남겨 둔 것도 지우고 사람에게 묻는다
                PassBox.forget(plop.id)
                self.login = nil
                return End(.login(say("이름이나 암호가 달라요. 다시 적어 주세요.")))
            case .lockedOut:
                self.login = nil
                return End(Lost(title: say("잠시 막혔어요"), sub: say("암호를 여러 번 틀려 Mac 이 막았어요. 5분 뒤에 다시 해 주세요.")))
            case .strange:
                return End(Lost(title: say("화면을 그리지 못했어요"), sub: say("화면을 그리다 멈췄어요. 다시 이으면 될 수 있어요.")))
            case .cut, nil:
                return End(.lost(Lost(title: say("연결이 끊겼어요"), sub: say("Mac 이 켜져 있는지 확인해 주세요."))), canRetry: true, wasLive: wasLive)
            }
        }

        private func hear(_ news: News, _ way: Road) async {
            switch news {
            case .opened(let width, let height, _):
                // 잠깐 끊겼다 다시 이은 것이면 보던 자리와 그림을 그대로 둔다
                if tiles.isEmpty || size != CGSize(width: width, height: height) { lay(width, height) }
                hand = Hand(road: way, width: width, height: height)
                phase = .live
                if isKeeping, let login {
                    isKeeping = false
                    if await PassBox.keep(login, for: plop.id) { tell(say("다음부터는 Face ID 로 열어요")) }
                }
            case .resized(let width, let height):
                hand = Hand(road: way, width: width, height: height)
                state = (try? await plop.screen()) ?? state
                lay(width, height)
            case .drawn(let new):
                let old = new.compactMap { tiles.updateValue($0, forKey: $0.at) }
                glass?.draw(new)
                await eye?.take(back: old)
            case .cursor(let cursor): glass?.cursor(cursor)
            }
        }

        private func lay(_ width: Int, _ height: Int) {
            size = CGSize(width: width, height: height)
            parts = Camera.parts(state?.displays ?? [], in: size)
            (tiles, part) = ([:], nil)
            glass?.use(size, [])
            aim()
        }

        private func aim() {
            if size.width > 0, let ask = plop.work.macAsks.first { show(ask) }
        }

        /// Mac 에 뜬 허용 창이 크게 보이게. 누르는 것은 사람이 한다.
        func show(_ ask: MacAsk) {
            let place = CGRect(x: ask.place.minX * size.width, y: ask.place.minY * size.height, width: ask.place.width * size.width, height: ask.place.height * size.height)
            glass?.look(at: place.insetBy(dx: -place.width * 0.06, dy: -place.height * 0.1))
        }

        /// 사람이 끊었거나 화면을 떠났다. `forgets` 가 아니면 돌아왔을 때 다시 묻지 않고 잇는다.
        func leave(forgets: Bool) {
            going?.cancel()
            going = nil
            road?.close()
            glass?.setTyping(false)
            (hand, mods, making) = (nil, [], "")
            if forgets { (login, tiles) = (nil, [:]) }
            if phase == .live || phase == .joining(isAgain: true) || phase == .joining(isAgain: false) { phase = .joining(isAgain: true) }
        }

        // MARK: 한마디와 클립보드

        func tell(_ words: String) {
            hint = words
            fading?.cancel()
            fading = Task {
                try? await Task.sleep(for: .seconds(2.4))
                if !Task.isCancelled { hint = nil }
            }
        }

        /// 폰에 복사해 둔 글을 Mac 에 붙여 넣는다.
        func paste(_ words: String) {
            guard let road, !words.isEmpty else { return tell(say("복사해 둔 글이 없어요")) }
            Task {
                guard await plop.copy(words, on: road) else { return tell(say("Mac 에 보내지 못했어요")) }
                hand?.strike(Keys.of("v"), with: [.command])
            }
        }

        /// Mac 에 복사해 둔 글을 폰으로 가져온다.
        func fetch() {
            guard let road else { return }
            Task {
                let words = try? await plop.copied(on: road)
                guard let words, !words.isEmpty else { return tell(words == nil ? say("Mac 에서 가져오지 못했어요") : say("Mac 에 복사해 둔 글이 없어요")) }
                Sender.copy(words)
                tell(say("Mac 의 글을 복사했어요"))
            }
        }

        // MARK: 글쇠

        func strike(_ keys: [UInt32], _ more: Set<Mod> = []) {
            hand?.strike(keys, with: mods.union(more))
            mods = []
        }

        func focus(_ isOn: Bool) { isTyping = isOn }
        func make(_ words: String) { making = words }

        func type(_ words: String) {
            // 꾸밈 글쇠와 함께면 한글 자판이어도 영문 글쇠로 친 것으로 본다
            strike(words.flatMap { Keys.of(mods.isEmpty ? $0 : Term.latin($0)) })
        }

        func press(_ key: Term.Key, _ with: Term.Mods) {
            guard let key = Keys.of(key) else { return }
            strike([key], Set([(Term.Mods.shift, Mod.shift), (.option, .option), (.control, .control)].filter { with.contains($0.0) }.map(\.1)))
        }

        // MARK: 이을 수 없는 까닭

        static func lost(_ no: ScreenNo) -> Lost {
            switch no {
            case .sharingOff: Lost(title: say("Mac 의 화면 공유가 꺼져 있어요"), sub: say("Mac 의 시스템 설정 > 일반 > 공유에서 화면 공유를 켜 주세요."))
            case .stopped: Lost(title: say("Mac 에서 화면 보기를 끊었어요"), sub: say("다시 보려면 잠시 뒤에 다시 열어 주세요."))
            case .busy: Lost(title: say("다른 기기에서 보고 있어요"), sub: say("그 기기에서 끊은 뒤 다시 해 주세요."))
            case .tooOften: Lost(title: say("잠깐 쉬었다가 다시 해 주세요"), sub: say("1분 사이에 너무 여러 번 이었어요."))
            case .notAllowed:
                Lost(title: say("이 아이폰은 화면 보기가 꺼져 있어요"), sub: say("Mac 의 plop 설정 > Mac > 화면 보기에서 켤 수 있어요."))
            case .needsTailscale:
                Lost(title: say("밖에서는 Tailscale 로 볼 수 있어요"), sub: say("아이폰과 Mac 에서 Tailscale 을 켜 주세요. 같은 Wi-Fi 에서는 그냥 열려요."))
            case .notHere: Lost(title: say("이 컴퓨터는 화면을 보여 줄 수 없어요"), sub: say("plop 을 새 판으로 바꾸면 될 수 있어요."), canRetry: false)
            case .fault: Lost(title: say("Mac 에 닿지 못했어요"), sub: say("Mac 이 켜져 있고 plop 이 돌고 있는지 확인해 주세요."))
            }
        }
    }

    /// 그림을 붙이는 유리.
    protocol Pane: AnyObject {
        func use(_ size: CGSize, _ tiles: [Tile])
        func draw(_ tiles: [Tile])
        func cursor(_ cursor: Cursor?)
        func show(_ part: CGRect?)
        /// 화면은 그대로 두고 그 자리를 크게 본다.
        func look(at place: CGRect)
        func setTyping(_ isOn: Bool)
    }
}
