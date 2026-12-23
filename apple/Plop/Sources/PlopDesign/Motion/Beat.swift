import SwiftUI

#if os(macOS)
/// 화면의 박자를 전한다. 창이 가려지면 시스템이 스스로 멈춘다.
struct Beat: NSViewRepresentable {
    let running: Bool
    let act: ((Frame) -> Void)?

    func makeNSView(context: Context) -> BeatView { BeatView() }

    func updateNSView(_ view: BeatView, context: Context) {
        view.act = act
        view.running = running
    }
}

final class BeatView: NSView {
    var act: ((Frame) -> Void)?
    var running = false { didSet { if running != oldValue { settle() } } }
    private var link: CADisplayLink?
    private var last: TimeInterval = 0

    override func viewDidMoveToWindow() {
        super.viewDidMoveToWindow()
        settle()
    }

    override func hitTest(_ point: NSPoint) -> NSView? { nil }

    private func settle() {
        link?.invalidate()
        link = nil
        last = 0
        guard running, window != nil else { return }
        let link = displayLink(target: self, selector: #selector(beat))
        link.add(to: .main, forMode: .common)
        self.link = link
    }

    @objc private func beat(_ link: CADisplayLink) {
        let time = link.targetTimestamp
        act?(Frame(time: time, step: last == 0 ? 0 : min(time - last, 0.1)))
        last = time
    }
}
#else
/// 화면의 박자를 전하고, 그동안 가장 빠른 주사율을 부탁한다.
struct Beat: UIViewRepresentable {
    let running: Bool
    let act: ((Frame) -> Void)?

    func makeUIView(context: Context) -> BeatView { BeatView() }

    func updateUIView(_ view: BeatView, context: Context) {
        view.act = act
        view.running = running
    }
}

final class BeatView: UIView {
    var act: ((Frame) -> Void)?
    var running = false { didSet { if running != oldValue { settle() } } }
    private var link: UIUpdateLink?
    private var last: TimeInterval = 0
    private var waiting = false

    override init(frame: CGRect) {
        super.init(frame: frame)
        isUserInteractionEnabled = false
    }

    @available(*, unavailable)
    required init?(coder: NSCoder) { nil }

    override func didMoveToWindow() {
        super.didMoveToWindow()
        settle()
    }

    /// 화면을 그리는 도중에 주사율을 바꾸면 UIKit 이 앱을 멈춘다. 그 차례가 끝난 뒤에 바꾼다.
    private func settle() {
        guard !waiting else { return }
        waiting = true
        DispatchQueue.main.async { [weak self] in
            self?.waiting = false
            self?.apply()
        }
    }

    /// CADisplayLink 만으로는 SwiftUI 의 움직임이 60 에 머문다. 화면 갱신 자체를 부탁해야 120 이 된다.
    private func apply() {
        guard running, let scene = window?.windowScene else {
            link?.isEnabled = false
            link = nil
            return
        }
        guard link == nil else { return }
        last = 0
        let link = UIUpdateLink(windowScene: scene)
        let top = Float(scene.screen.maximumFramesPerSecond)
        link.preferredFrameRateRange = CAFrameRateRange(minimum: min(80, top), maximum: top, preferred: top)
        link.requiresContinuousUpdates = true
        link.addAction(to: .beforeCADisplayLinkDispatch) { [weak self] _, info in
            self?.beat(info.estimatedPresentationTime)
        }
        link.isEnabled = true
        self.link = link
    }

    private func beat(_ time: TimeInterval) {
        act?(Frame(time: time, step: last == 0 ? 0 : min(time - last, 0.1)))
        last = time
    }
}
#endif
