import Testing
@testable import PlopWater

/// 물소리와 톡.
struct SoundTests {
    private func cue(_ cue: Cue, _ scene: Situation, _ strength: Double = 0.5, radius: Double = 14) -> Mind.Felt {
        .cue(cue, strength: strength, at: .zero, radius: radius, scene: scene, isTalking: false)
    }

    @Test func only_one_sound_rings_at_a_time() {
        var voice = Voice()
        #expect(voice.hear(cue(.snap, .touching), at: 0) { _ in 0.2 }?.name == .pinch)
        #expect(voice.hear(cue(.snap, .touching), at: 0.1) { _ in 0.2 } == nil)
        let join = voice.hear(cue(.join, .touching), at: 0.15) { _ in 0.2 }
        #expect(join?.name == .join && join?.cut == 0.03)
        #expect(voice.hear(cue(.snap, .touching), at: 0.5) { _ in 0.2 }?.cut == 0)
    }

    @Test func nothing_is_heard_or_felt_when_nobody_asked() {
        for scene in [Situation.working, .idle, .asking, .hearing] {
            for item in [Cue.snap, .join, .seat, .land, .touch, .tap].map({ cue($0, scene) }) {
                var voice = Voice()
                #expect(voice.hear(item, at: 0) { _ in 0.2 } == nil && Haptics.strength(of: item) == nil)
            }
        }
    }

    @Test func the_sent_drop_sinks_in_with_its_own_sound_once() {
        var voice = Voice()
        _ = voice.hear(.scene(.sending), at: 0) { _ in 0.1 }
        #expect(voice.hear(cue(.join, .sending), at: 1) { _ in 0.1 }?.name == .gulp)
        #expect(voice.hear(cue(.join, .sending), at: 2) { _ in 0.1 }?.name == .join)
        _ = voice.hear(.scene(.finishing), at: 3) { _ in 0.1 }
        #expect(voice.hear(cue(.join, .finishing), at: 4) { _ in 0.1 }?.name == .done)
    }

    @Test func a_smaller_movement_is_quieter() throws {
        var voice = Voice()
        let small = try #require(voice.hear(cue(.snap, .touching, 0.3, radius: 8), at: 0) { _ in 0.1 })
        let large = try #require(voice.hear(cue(.snap, .touching, 0.9, radius: 20), at: 1) { _ in 0.1 })
        #expect(small.decibels < large.decibels && large.decibels <= 0)
    }

    @Test func a_tap_is_soft_and_never_hard() {
        var all: [Mind.Felt] = [.sent, .opened, .hand(0.4), .tapped(.burstPair), .tapped(.touchRipple)]
        for scene in Situation.allCases { all += [Cue.snap, .join, .seat, .land, .touch].map { cue($0, scene, 1) } }
        for item in all { #expect((0...0.55).contains(Haptics.strength(of: item) ?? 0)) }
    }
}
