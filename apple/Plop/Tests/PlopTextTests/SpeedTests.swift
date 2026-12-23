#if DEBUG && os(macOS)
import AppKit
import SwiftUI
import Testing

@testable import PlopText

/// 화면 밖의 창에서 굴리며 한 장을 만드는 데 드는 시간을 잰다. `PLOP_PICTURES` 를 줄 때만 돈다.
@MainActor @Suite(.serialized) struct Speed {
    private func stage(_ view: some View, _ size: CGSize) -> (NSWindow, NSHostingView<AnyView>) {
        let window = NSWindow(contentRect: CGRect(origin: CGPoint(x: -30_000, y: -30_000), size: size), styleMask: .borderless, backing: .buffered, defer: false)
        window.isReleasedWhenClosed = false
        let host = NSHostingView(rootView: AnyView(view.frame(width: size.width, height: size.height)))
        window.contentView = host
        host.layoutSubtreeIfNeeded()
        return (window, host)
    }

    /// 화면이 한 번 바뀌는 데 필요한 일을 모두 마친다.
    private func draw(_ host: NSView, in window: NSWindow) {
        RunLoop.main.run(mode: .default, before: .distantPast)
        host.layoutSubtreeIfNeeded()
        window.displayIfNeeded()
        CATransaction.flush()
    }

    private func scroller(in view: NSView) -> NSScrollView? {
        if let s = view as? NSScrollView, s.hasVerticalScroller || (s.documentView?.frame.height ?? 0) > s.frame.height + 100 { return s }
        return view.subviews.lazy.compactMap { scroller(in: $0) }.first
    }

    /// 한 장마다 걸린 시간. `work` 는 이 줄기가 실제로 일한 시간이라, 다른 프로그램이 바쁠 때도 믿을 수 있다.
    private struct Frames {
        var wall: [Double] = [], work: [Double] = []

        mutating func time(_ body: () -> Void) {
            let clock = ContinuousClock(), start = clock.now, busy = clock_gettime_nsec_np(CLOCK_THREAD_CPUTIME_ID)
            body()
            work.append(Double(clock_gettime_nsec_np(CLOCK_THREAD_CPUTIME_ID) - busy) / 1e6)
            wall.append((clock.now - start) / .milliseconds(1))
        }

        func say(_ name: String) {
            let line = { (title: String, times: [Double]) in
                let t = times.sorted(), at = { (p: Double) in t.isEmpty ? "-" : String(format: "%.2f", t[min(t.count - 1, Int(Double(t.count) * p))]) }
                return "\(title) 가운데 \(at(0.5)) · 95% \(at(0.95)) · 99% \(at(0.99)) · 가장 긴 것 \(at(1)) · 8ms 넘은 것 \(t.count { $0 > 8 })"
            }
            print("측정: \(name) \(wall.count)장 (ms) | \(line("일한 시간", work)) | \(line("지난 시간", wall))")
        }
    }

    private func roll(_ name: String, _ view: some View, step: CGFloat = 60, most: Int = 900) async throws {
        let (window, host) = stage(view, CGSize(width: 760, height: 900))
        try await Task.sleep(for: .milliseconds(400))
        let scroll = try #require(scroller(in: host))
        let clip = scroll.contentView, laps = ProcessInfo.processInfo.environment["PLOP_LAPS"].flatMap(Int.init) ?? 1
        var frames = Frames(), y: CGFloat = 0
        while frames.wall.count < most * laps {
            y += step
            if y > (scroll.documentView?.frame.height ?? 0) - 900 { y = 0 }
            frames.time {
                clip.scroll(to: CGPoint(x: 0, y: y))
                scroll.reflectScrolledClipView(clip)
                draw(host, in: window)
            }
        }
        frames.say("굴리기 \(name)")
        window.contentView = nil
        window.close()
    }

    @Test(.enabled(if: Camera.folder != nil)) func scrolling_a_mixed_page() async throws {
        let long = (0..<60).map { i in Sample.report.replacingOccurrences(of: "## 무엇을", with: "## \(i) 무엇을") }.joined(separator: "\n\n")
        try await roll("긴 글", Page(await Writing.read(long)))
    }

    @Test(.enabled(if: Camera.folder != nil)) func scrolling_plain_paragraphs() async throws {
        let prose = (0..<800).map { "문단 \($0). 지난 석 달의 자료를 모아 보니 **평일 저녁이 주말보다 많이 팔렸어요.** 손님은 줄지 않았는데 한 사람이 사는 책이 늘었고, 그 대부분이 낭독회가 있던 날이었어요." }.joined(separator: "\n\n")
        try await roll("글만", Page(await Writing.read(prose)))
    }

    @Test(.enabled(if: Camera.folder != nil)) func scrolling_changes() async throws {
        let lines = (0..<750).map { $0 % 3 == 0 ? "-    let value\($0) = \($0) // 옛 값" : $0 % 3 == 1 ? "+    let value\($0 - 1) = \($0) // 새 값" : "     그대로인 줄 \($0)" }.joined(separator: "\n")
        let files = (0..<2).map { "diff --git a/\($0).swift b/\($0).swift\n--- a/\($0).swift\n+++ b/\($0).swift\n@@ -1,500 +1,500 @@\n" + lines }.joined(separator: "\n")
        try await roll("바뀐 줄", Changes(await Patch.read(files)))
    }

    @Test(.enabled(if: Camera.folder != nil)) func scrolling_output() async throws {
        let output = Output((0..<20_000).map { "\u{1B}[90m12:00:\($0 % 60)\u{1B}[0m 책을 꽂았어요 \($0)" }.joined(separator: "\n"))
        await output.settled()
        try await roll("출력", Log(output))
    }

    /// 조각의 갈래마다, 처음 나타날 때 드는 시간.
    @Test(.enabled(if: Camera.folder != nil)) func the_first_showing_of_each_kind() async throws {
        let parts = Writing(Sample.report + "\n\n" + Sample.extra).parts
        let shelf = Shelf()
        let (window, host) = stage(Showing(shelf: shelf), CGSize(width: 700, height: 2_000))
        var said: Set<String> = []
        let only = ProcessInfo.processInfo.environment["PLOP_PART"].flatMap(Int.init)
        for part in parts {
            let kind = part.isProse ? "글 \(part.blocks.count)덩이" : String("\(part.blocks[0].body)".prefix { $0 != "(" })
            guard said.insert(kind).inserted, only.map({ part.blocks[0].id == $0 }) ?? true else { continue }
            var best = Double.infinity
            for _ in 0..<(only == nil ? 12 : 900) {
                shelf.part = nil
                draw(host, in: window)
                try await Task.sleep(for: .milliseconds(5))
                shelf.part = part
                let busy = clock_gettime_nsec_np(CLOCK_THREAD_CPUTIME_ID)
                draw(host, in: window)
                best = min(best, Double(clock_gettime_nsec_np(CLOCK_THREAD_CPUTIME_ID) - busy) / 1e6)
            }
            print("측정: 처음 보이기 \(kind) \(String(format: "%.2f", best)) ms, \(part.blocks[0].id)")
        }
        window.close()
    }

    @Observable final class Shelf { var part: Part? }

    private struct Showing: View {
        let shelf: Shelf
        @State private var folding = Folding()
        var body: some View {
            VStack(alignment: .leading, spacing: 0) {
                if let part = shelf.part { PartRow(part: part, folding: folding, finder: nil) }
                Spacer(minLength: 0)
            }
            .environment(\.room, 700)
            .typeset()
        }
    }

    /// 늘어나는 글: 화면이 한 번 따라오는 데 드는 시간.
    @Test(.enabled(if: Camera.folder != nil)) func a_growing_answer_follows_quickly() async throws {
        let live = Live()
        struct Growing: View {
            let live: Live
            // 앱이 그릴 때마다 새 클로저를 건네는 흔한 꼴
            var body: some View { Page(live.writing).textActs(Acts(open: { _ in _ = live })) }
        }
        let (window, host) = stage(Growing(live: live), CGSize(width: 760, height: 3_000))
        var frames = Frames()
        let letters = Array(Sample.report)
        for start in stride(from: 0, to: letters.count, by: 12) {
            // 읽는 일은 다른 줄기에서 하므로, 여기서 재는 것은 화면을 바꾸는 줄기가 일한 시간뿐이다
            let clock = ContinuousClock(), begin = clock.now, busy = clock_gettime_nsec_np(CLOCK_THREAD_CPUTIME_ID)
            live.add(String(letters[start..<min(start + 12, letters.count)]))
            await live.settled()
            draw(host, in: window)
            frames.work.append(Double(clock_gettime_nsec_np(CLOCK_THREAD_CPUTIME_ID) - busy) / 1e6)
            frames.wall.append((clock.now - begin) / .milliseconds(1))
        }
        frames.say("늘어나는 글")
        window.close()
    }
}
#endif
