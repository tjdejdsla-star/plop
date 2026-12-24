import Foundation
import PlopDesign
import SwiftUI

extension Glance {
    /// 위젯이 말하는 지금의 일. 내 답을 기다리느라 멈춘 일이 먼저다.
    var now: Work? { stuck ?? works.first }

    /// 그다음에 할 일.
    var queue: [Work] { Array((stuck == nil ? works.dropFirst() : works[...]) + nexts) }

    /// 맨 앞의 물음.
    var ask: Ask? { asks.first(where: \.isBlock) ?? asks.first }
}

extension Kept {
    nonisolated var isStale: Bool { trouble == .away && !isLost }

    /// 닿지 않는데 보일 조금 전 것도 없다.
    private nonisolated var isLost: Bool { trouble == .away && glance.at == .distantPast }

    /// 일 대신 말할 사정.
    var problem: String? {
        if trouble == .alone { return say("앱에서 내 Mac 을 다시 연결해 주세요") }
        return isLost ? say("plop 에 닿지 않아요") : nil
    }

    var hint: String? {
        if trouble == .alone { return say("연결이 풀렸어요") }
        return isLost ? say("Mac 이 잠들었거나 꺼져 있을 수 있어요") : nil
    }

    /// 위젯을 누르면 갈 곳. 내 차례가 먼저다.
    nonisolated var spot: URL? {
        if trouble == .alone { return Spot.pair }
        return glance.asks.isEmpty ? Spot.home : Spot.turns
    }

    /// 동그라미를 누르면 갈 곳. 쉴 때는 바로 쓴다.
    nonisolated var ring: URL? {
        let isIdle = glance.asks.isEmpty && glance.works.isEmpty && glance.stuck == nil && trouble != .alone && !isLost
        return isIdle ? Spot.write : spot
    }
}

/// 위젯이 여는 자리.
nonisolated enum Spot {
    static let write = URL(string: "plop://write")
    static let turns = URL(string: "plop://turns")
    static let home = URL(string: "plop://home")
    static let pair = URL(string: "plop://pair")
    static let projects = URL(string: "plop://projects")
}
