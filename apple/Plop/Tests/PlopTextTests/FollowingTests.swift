import SwiftUI
import Testing

@testable import PlopText

/// 이어지는 출력의 끝을 따라가기.
@MainActor struct Following {
    @Observable final class Size { var height: CGFloat = 500 }

    private struct Bench: View {
        let output: Output, size: Size
        var body: some View { Log(output).frame(height: size.height).frame(maxHeight: .infinity, alignment: .top) }
    }

    private func rest(_ window: NativeWindow, _ output: Output) async throws {
        await output.settled()
        for _ in 0..<6 {
            try await Task.sleep(for: .milliseconds(50))
            Camera.settle(window)
        }
    }

    /// 어림한 높이가 고쳐지며 끝이 멀어지므로 닿을 때까지 내려간다.
    private func goDown(_ window: NativeWindow) async throws {
        for _ in 0..<20 where Camera.left(window) > 1 {
            Camera.scroll(window, to: Camera.top(window) + Camera.left(window))
            try await Task.sleep(for: .milliseconds(20))
            Camera.settle(window)
        }
    }

    /// 긴 줄이 몰린 데가 있어 쉰 줄 묶음의 높이가 서로 크게 다르다.
    private func lines(_ range: Range<Int>) -> String { range.map { "\($0) 번째 줄을 살폈어요" + String(repeating: " 그다음 칸도 살폈고요", count: $0 / 50 % 3 * ($0 % 4)) + "\n" }.joined() }

    /// 위로 굴리면 어떤 손짓으로 굴렸든 멈춰 서고, 끝으로 돌아오면 다시 따라간다.
    @Test func the_tail_is_followed_until_the_reader_goes_up() async throws {
        let output = Output(lines(0..<200)), window = try Camera.window(Bench(output: output, size: Size()), CGSize(width: 390, height: 500))
        defer { Camera.close(window) }
        try await rest(window, output)
        #expect(Camera.left(window) < 12, "처음에 끝을 보인다")
        output.add(lines(200..<230))
        try await rest(window, output)
        #expect(Camera.left(window) < 12, "늘어나도 끝을 보인다")

        Camera.scroll(window, to: Camera.top(window) - 700)
        try await rest(window, output)
        let top = Camera.top(window)
        output.add(lines(230..<260))
        try await rest(window, output)
        #expect(abs(Camera.top(window) - top) < 1 && Camera.left(window) > 600, "읽는 자리가 움직였다")

        try await goDown(window)
        try await rest(window, output)
        output.add(lines(260..<290))
        try await rest(window, output)
        #expect(Camera.left(window) < 12, "돌아오면 다시 따라간다")
    }

    /// 줄이 쏟아지는 동안 천천히 올라가도 끝으로 끌려가지 않는다.
    @Test func a_slow_move_up_gets_away_from_a_busy_tail() async throws {
        let output = Output(lines(0..<200)), window = try Camera.window(Log(output), CGSize(width: 390, height: 500))
        defer { Camera.close(window) }
        try await rest(window, output)
        for step in 0..<12 {
            Camera.scroll(window, to: Camera.top(window) - 6)
            output.add(lines(200 + step..<201 + step))
            try await Task.sleep(for: .milliseconds(40))
            Camera.settle(window)
        }
        #expect(Camera.left(window) > 60)
    }

    /// 줄이 늘고 오래된 줄을 버릴 때가 되어도 읽던 줄은 그 자리에 있다. 버리는 것은 끝으로 돌아온 뒤에 한다.
    @Test func new_lines_do_not_move_what_is_read() async throws {
        let size = CGSize(width: 390, height: 500), output = Output(lines(0..<400), most: 400), window = try Camera.window(Log(output), size)
        defer { Camera.close(window) }
        try await rest(window, output)
        for _ in 0..<40 {
            Camera.scroll(window, to: Camera.top(window) - 60)
            try await Task.sleep(for: .milliseconds(10))
            Camera.settle(window)
        }
        try await rest(window, output)
        let first = output.chunks[0].id, before = try Camera.picture(window)
        for start in stride(from: 400, to: 600, by: 20) {
            output.add(lines(start..<start + 20))
            try await rest(window, output)
        }
        #expect(try Pixels.different(before, Camera.picture(window), size) < 40)

        try await goDown(window)
        try await rest(window, output)
        output.add(lines(600..<620))
        try await rest(window, output)
        #expect(output.chunks[0].id > first && Camera.left(window) < 12)
    }

    @Test func a_smaller_window_still_shows_the_tail() async throws {
        let output = Output(lines(0..<200)), size = Size(), window = try Camera.window(Bench(output: output, size: size), CGSize(width: 390, height: 500))
        defer { Camera.close(window) }
        try await rest(window, output)
        size.height = 300
        try await rest(window, output)
        #expect(Camera.left(window) < 12)
    }
}
