import AVFoundation
import Foundation
import Observation

/// 소리를 내는 것 하나. 영상이나 소리를 새로 틀면 먼저 틀어 둔 것이 멈춘다.
@Observable public final class Speaker {
    /// 지금 소리를 내는 것. 저마다 제 번호를 쥐고 있다가 번호가 바뀌면 멈춘다.
    public private(set) var now: UUID?

    public func take(_ id: UUID) {
        #if os(iOS)
        // 무음 스위치가 켜져 있어도 사람이 손수 튼 소리는 들려야 한다
        try? AVAudioSession.sharedInstance().setCategory(.playback, mode: .default)
        try? AVAudioSession.sharedInstance().setActive(true)
        #endif
        now = id
    }

    public func leave(_ id: UUID) {
        if now == id { now = nil }
    }

    public func player(_ asset: AVURLAsset) -> AVPlayer {
        let player = AVPlayer(playerItem: AVPlayerItem(asset: asset))
        #if DEBUG
        // 저절로 누르며 시험하는 동안 사람의 기기에서 소리가 나지 않게
        player.isMuted = true
        #endif
        return player
    }
}
