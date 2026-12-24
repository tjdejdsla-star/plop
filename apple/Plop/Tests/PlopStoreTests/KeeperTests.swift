import Foundation
import PlopData
import Testing
@testable import PlopStore

/// 지어낸 macOS. 진짜로 올리거나 켜지 않는다.
private final class FakeMac {
    var listing = Keeper.Listing.off
    var isUp = false
    /// 몇 번 물어본 뒤에 켜지나(macOS 가 스스로 다시 켜는 사이).
    var wakesAfter: Int?
    /// 앱에 든 것과, 지금 도는 것의 표.
    var mark: String? = "하나"
    var running = ""
    var isSettled = true
    /// 올리거나 밀면 켜지나.
    var wakes = true
    /// 껐다 켜라는 말이 듣나. macOS 가 물리치면 앞의 것이 그대로 돈다.
    var obeys = true
    var needsConsent = false
    var refuses = false
    private(set) var did: [String] = []

    private func wake() { (isUp, running) = (wakes, mark ?? "") }

    func keeper(patience: Duration = .milliseconds(40)) -> Keeper {
        Keeper(
            Keeper.Hands(
                isSettled: isSettled, mark: { self.mark },
                running: {
                    if let left = self.wakesAfter {
                        self.wakesAfter = left > 0 ? left - 1 : nil
                        self.isUp = left == 0
                    }
                    return self.isUp ? self.running : nil
                }, listing: { self.listing },
                list: {
                    self.did.append("올림")
                    if self.refuses { throw CocoaError(.fileNoSuchFile) }
                    self.listing = self.needsConsent ? .needsConsent : .on
                    if self.needsConsent { throw CocoaError(.featureUnsupported) }
                    self.wake()
                },
                kick: {
                    self.did.append("다시")
                    if self.obeys { self.wake() }
                }, openSettings: { self.did.append("설정") }),
            patience: patience, beat: .milliseconds(4))
    }
}

private func fresh() -> UserDefaults { UserDefaults(suiteName: "plop-tests-\(UUID().uuidString)") ?? .standard }

@Suite struct KeeperTests {
    @Test func the_first_time_it_is_listed_and_waited_for() async {
        let mac = FakeMac(), keeper = mac.keeper()
        await keeper.start()
        #expect(keeper.state == .on && mac.did == ["올림"])
        await keeper.start()
        #expect(mac.did == ["올림"], "이미 켜져 있으면 건드리지 않는다")
    }

    @Test func when_consent_is_needed_it_waits_for_the_person() async {
        let mac = FakeMac(), keeper = mac.keeper()
        mac.needsConsent = true
        await keeper.start()
        #expect(keeper.state == .needsConsent && mac.did == ["올림"])
        await keeper.look()
        #expect(keeper.state == .needsConsent && mac.did == ["올림"], "아직이면 또 올리지 않는다")
        (mac.listing, mac.isUp) = (.on, true)
        await keeper.look()
        #expect(keeper.state == .on)
    }

    @Test func from_a_disk_image_nothing_is_listed() async {
        let mac = FakeMac()
        mac.isSettled = false
        let keeper = mac.keeper()
        await keeper.start()
        #expect(keeper.state == .misplaced && mac.did.isEmpty)
    }

    @Test func a_listed_but_silent_one_is_pushed_once_and_then_told() async {
        let mac = FakeMac(), keeper = mac.keeper()
        (mac.listing, mac.wakes) = (.on, false)
        await keeper.start()
        guard case .stuck = keeper.state else { return #expect(Bool(false), "켜지지 않은 것을 켜졌다고 한다") }
        #expect(mac.did == ["다시"])
        mac.wakes = true
        #expect(await keeper.restart() && keeper.state == .on)
    }

    @Test func a_refusal_is_told() async {
        let mac = FakeMac(), keeper = mac.keeper()
        mac.refuses = true
        await keeper.start()
        guard case .stuck = keeper.state else { return #expect(Bool(false)) }
        #expect(mac.did == ["올림"])
    }

    @Test func after_an_update_the_old_one_is_changed_when_idle() async {
        let mac = FakeMac()
        await mac.keeper().start()
        mac.mark = "둘"
        let next = mac.keeper()
        await next.start()
        #expect(next.state == .on && next.isOld && mac.did == ["올림"], "하는 일이 있을 수 있다. 바로 끄지 않는다")
        await next.renew()
        #expect(!next.isOld && next.state == .on && mac.did == ["올림", "다시"])
        await next.renew()
        #expect(mac.did.count == 2)
        let last = mac.keeper()
        await last.start()
        #expect(!last.isOld)
    }

    @Test func an_old_one_that_would_not_go_is_not_taken_for_the_new() async {
        let mac = FakeMac()
        await mac.keeper().start()
        (mac.mark, mac.obeys) = ("둘", false)
        let next = mac.keeper()
        await next.start()
        await next.renew()
        #expect(next.isOld && next.state == .on, "앞의 것이 답하는 동안은 쓸 수 있다")
        for _ in 0..<5 { await next.renew() }
        #expect(mac.did.count { $0 == "다시" } == 3, "듣지 않는 것을 끝없이 밀지 않는다")
        mac.obeys = true
        let last = mac.keeper()
        await last.start()
        await last.renew()
        #expect(!last.isOld && mac.running == "둘")
    }

    @Test func one_that_keeps_dying_is_not_pushed_forever() async {
        let mac = FakeMac(), keeper = mac.keeper()
        await keeper.start()
        for _ in 0..<5 {
            mac.isUp = false
            await keeper.lost()
        }
        guard case .stuck = keeper.state else { return #expect(Bool(false)) }
        #expect(mac.did.count { $0 == "다시" } == 3)
    }

    @Test func a_short_silence_is_left_to_the_system() async {
        // 느린 컴퓨터에서도 세 번은 물어볼 만큼
        let mac = FakeMac(), keeper = mac.keeper(patience: .seconds(20))
        await keeper.start()
        (mac.isUp, mac.wakesAfter) = (false, 2)
        await keeper.lost()
        #expect(keeper.state == .on && mac.did == ["올림"])
    }
}

@Suite struct UpdaterTests {
    private final class FakeShop {
        var version = "3.1.0"
        var isOnline = true
        var hasGoodSeal = true
        var last: String?
        private(set) var did: [String] = []

        func updater(_ current: String, _ kept: UserDefaults, canSwap: Bool = true) -> Updater {
            Updater(
                Version(current),
                Updater.Hands(
                    canSwap: canSwap,
                    posted: {
                        self.did.append("보기")
                        guard self.isOnline else { throw URLError(.notConnectedToInternet) }
                        let name = "plop-\(self.version).dmg"
                        return [["published_at": "2026-10-01T00:00:00Z", "assets": [["name": .string(name), "browser_download_url": .string("https://example.com/\(name)"), "digest": .string("sha256:" + String(repeating: "b", count: 64))]]]]
                    },
                    fetch: { _, told in
                        self.did.append("받기")
                        guard self.isOnline else { throw URLError(.networkConnectionLost) }
                        told(0.5)
                        return URL(filePath: "/받은것.dmg")
                    },
                    unpack: { _, _ in
                        guard self.hasGoodSeal else { throw Updater.Trouble("서명이 달라요") }
                        return URL(filePath: "/새것.app")
                    },
                    backup: { self.did.append("백업") }, swap: { self.did.append("바꿈 \($0.lastPathComponent)") },
                    last: { self.last.map { (Version($0), URL(filePath: "/앞것.app")) } }, reopen: { self.did.append("다시 켬") }), kept: kept)
        }
    }

    private let night = Calendar.current.date(bySettingHour: 3, minute: 0, second: 0, of: .now) ?? .now

    @Test func a_new_one_is_found_taken_backed_up_and_put_in_place() async {
        let shop = FakeShop(), updater = shop.updater("3.0.0", fresh())
        #expect(await updater.look(takesPreview: false)?.version == Version("3.1.0"))
        await updater.take()
        #expect(shop.did == ["보기", "받기", "백업", "바꿈 새것.app", "다시 켬"])
    }

    @Test func the_same_or_an_older_one_is_not_new() async {
        let shop = FakeShop(), updater = shop.updater("3.1.0", fresh())
        #expect(await updater.look(takesPreview: false) == nil && updater.state == .idle && updater.looked != nil)
    }

    @Test func a_wrong_seal_stops_it_and_it_is_not_tried_again_by_itself() async {
        let shop = FakeShop(), kept = fresh(), updater = shop.updater("3.0.0", kept)
        shop.hasGoodSeal = false
        await updater.look(takesPreview: false)
        await updater.take()
        #expect(updater.state == .failed("서명이 달라요") && !shop.did.contains { $0.hasPrefix("바꿈") })
        shop.hasGoodSeal = true
        await updater.look(takesPreview: false)
        await updater.tend(UpdatePlan(), isBusy: false, now: night)
        #expect(!shop.did.contains("다시 켬"))
    }

    @Test func a_cut_line_is_tried_again_the_next_night() async {
        let shop = FakeShop(), updater = shop.updater("3.0.0", fresh())
        await updater.look(takesPreview: false)
        shop.isOnline = false
        await updater.take()
        guard case .failed = updater.state else { return #expect(Bool(false)) }
        shop.isOnline = true
        await updater.look(takesPreview: false)
        await updater.tend(UpdatePlan(), isBusy: false, now: night)
        #expect(shop.did.last == "다시 켬")
    }

    @Test func by_itself_it_looks_once_a_day_and_never_changes_while_working() async {
        let shop = FakeShop(), updater = shop.updater("3.0.0", fresh())
        await updater.tend(UpdatePlan(), isBusy: true, now: night)
        await updater.tend(UpdatePlan(), isBusy: true, now: night)
        #expect(shop.did == ["보기"])
        await updater.tend(UpdatePlan(), isBusy: false, now: night)
        #expect(shop.did.last == "다시 켬")
    }

    @Test func a_new_one_whose_core_does_not_wake_goes_back() async {
        let shop = FakeShop(), kept = fresh(), old = shop.updater("3.0.0", kept)
        await old.look(takesPreview: false)
        await old.take()
        shop.last = "3.0.0"
        let new = shop.updater("3.1.0", kept)
        new.confirm(isUp: false)
        #expect(shop.did.suffix(2) == ["바꿈 앞것.app", "다시 켬"])
        // 돌아온 뒤에는 그 판을 저절로 다시 올리지 않는다
        shop.last = "3.1.0"
        let back = shop.updater("3.0.0", kept)
        #expect(back.last == nil, "되돌리기가 새 판으로 가지 않는다")
        await back.look(takesPreview: false)
        let before = shop.did.count
        await back.tend(UpdatePlan(), isBusy: false, now: night)
        #expect(shop.did.count == before)
    }

    @Test func a_new_one_that_woke_stays() async {
        let shop = FakeShop(), kept = fresh(), old = shop.updater("3.0.0", kept)
        await old.look(takesPreview: false)
        await old.take()
        shop.last = "3.0.0"
        shop.updater("3.1.0", kept).confirm(isUp: true)
        let count = shop.did.count
        shop.updater("3.1.0", kept).confirm(isUp: false)
        #expect(shop.did.count == count, "이미 자리 잡은 판은 나중에 본체가 멎어도 되돌리지 않는다")
    }

    @Test func one_built_by_hand_does_not_change_itself() async {
        let shop = FakeShop(), updater = shop.updater("3.0.0", fresh(), canSwap: false)
        await updater.tend(UpdatePlan(), isBusy: false, now: night)
        #expect(shop.did.isEmpty)
    }
}
