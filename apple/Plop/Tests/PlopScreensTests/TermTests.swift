import Foundation
import Testing

@testable import PlopScreens

private struct Shell {
    var machine: Term.Machine
    private var reader = Term.Reader()

    init(_ columns: Int = 20, _ rows: Int = 5) { machine = Term.Machine(columns: columns, rows: rows) }

    @discardableResult
    mutating func say(_ text: String) -> Shell {
        reader.read(text, into: &machine)
        return self
    }

    var lines: [String] {
        (machine.oldest..<machine.end).map { machine.text(Term.Span(from: .init(line: $0, x: 0), to: .init(line: $0, x: machine.columns))) }
    }
    var text: String { machine.text(machine.everything).trimmingCharacters(in: .whitespacesAndNewlines) }
    var cursor: [Int] { [machine.plane.x, machine.plane.y] }
    subscript(x: Int, y: Int) -> Term.Cell { machine.plane.strips[y].cells[x] }
}

struct TermTests {
    @Test func words_and_wide_letters_take_their_own_cells() {
        var shell = Shell()
        shell.say("ab가나🙂c")
        #expect(shell.lines[0] == "ab가나🙂c")
        #expect(shell.cursor == [9, 0])
        #expect(shell[2, 0].style.contains(.wide) && shell[3, 0].style.contains(.tail))
        // 두 칸 글자의 한쪽을 덮으면 남은 쪽이 빈다
        shell.say("\u{1B}[1;4Hx")
        #expect(shell.lines[0] == "ab x나🙂c")
    }

    @Test func letters_that_join_share_one_cell() {
        var shell = Shell()
        shell.say("\u{1112}\u{1161}\u{11AB}e\u{301}👨‍👩‍👧🇰🇷|")
        #expect(shell.lines[0].hasPrefix("한é👨‍👩‍👧🇰🇷|"))
        #expect(shell.cursor == [8, 0])
    }

    @Test func a_full_line_folds_only_when_the_next_letter_comes() {
        var shell = Shell(20, 3)
        shell.say(String(repeating: "a", count: 20))
        #expect(shell.cursor == [19, 0])
        shell.say("\r\nb")
        #expect(shell.lines[1] == "b")
        shell.say("\u{1B}[H\u{1B}[2J" + String(repeating: "가", count: 11))
        #expect(shell.machine.plane.strips[0].wraps && shell.lines[1] == "가")
    }

    @Test func orders_split_between_two_messages_still_work() {
        var shell = Shell()
        for part in ["\u{1B}", "[3", "1;1", "mred", "\u{1B}[", "0m"] { shell.say(part) }
        #expect(shell[0, 0].ink == .table(1) && shell[0, 0].style.contains(.bold))
        #expect(shell.machine.plane.pen == Term.Cell())
    }

    @Test func colors_come_in_every_spelling() {
        var shell = Shell()
        shell.say("\u{1B}[38;5;208ma\u{1B}[38;2;1;2;3mb\u{1B}[38:2::4:5:6mc\u{1B}[48:5:9md\u{1B}[4:3me\u{1B}[4:0;39;49mf\u{1B}[95mg")
        let inks = (0..<4).map { shell[$0, 0].ink }
        #expect(inks == [.table(208), .exact(1, 2, 3), .exact(4, 5, 6), .exact(4, 5, 6)])
        #expect(shell[3, 0].paper == .table(9))
        #expect(shell[4, 0].style == .underline && shell[5, 0].style == [] && shell[5, 0].ink == .usual)
        #expect(shell[6, 0].ink == .table(13))
    }

    @Test func lines_pushed_off_the_top_can_be_read_again() {
        var shell = Shell(20, 3)
        for n in 1...6 { shell.say("line \(n)\r\n") }
        #expect(shell.lines == ["line 1", "line 2", "line 3", "line 4", "line 5", "line 6", ""])
        #expect(shell.machine.base == 4)
        // 화면을 지워도 지난 글은 남고, 되감기까지 지우라고 하면 지운다
        shell.say("\u{1B}[H\u{1B}[2J")
        #expect(shell.lines.count == 7)
        shell.say("\u{1B}[3J")
        #expect(shell.lines == ["", "", ""] && shell.machine.base == 4)
    }

    @Test func a_scrolling_part_leaves_the_rest_alone() {
        var shell = Shell(20, 5)
        shell.say("1\r\n2\r\n3\r\n4\r\n5\u{1B}[2;4r\u{1B}[4;1H\nnew")
        #expect(shell.lines == ["1", "3", "4", "new", "5"])
        shell.say("\u{1B}[2;1H\u{1B}[L\u{1B}[r")
        #expect(shell.lines == ["1", "", "3", "4", "5"])
        #expect(shell.machine.past.isEmpty)
    }

    @Test func another_screen_goes_away_without_a_trace() {
        var shell = Shell(20, 3)
        shell.say("$ vim\u{1B}[?1049h\u{1B}[2J\u{1B}[HHELLO")
        #expect(shell.lines == ["HELLO", "", ""])
        shell.machine.resize(30, 4)
        shell.say("\u{1B}[?1049l!")
        #expect(shell.text == "$ vim!")
    }

    @Test func a_new_width_folds_the_words_again() {
        var shell = Shell(20, 4)
        shell.say("\(String(repeating: "가나다라마", count: 5))\r\nend\r\n$ ")
        let before = shell.text
        #expect(shell.lines.count == 5)
        shell.machine.resize(50, 4)
        #expect(shell.text == before && shell.cursor[0] == 2)
        #expect(shell.lines[0] == String(repeating: "가나다라마", count: 5))
        shell.machine.resize(21, 4)
        #expect(shell.text == before)
        #expect(shell.machine.strip(shell.machine.oldest)?.cells.count == 21)
        shell.say("ls")
        #expect(shell.text == before + " ls")
    }

    @Test func a_wide_letter_at_the_end_of_a_line_stays_when_the_width_changes() {
        var shell = Shell(20, 4)
        shell.say("금 토  \r\n안녕하세요\r\n$ ")
        for width in [30, 10, 21, 20] {
            shell.machine.resize(width, 4)
            #expect(shell.lines == ["금 토", "안녕하세요", "$", ""])
        }
    }

    @Test func a_cleared_screen_stays_clear_when_the_window_grows() {
        var shell = Shell(20, 3)
        for n in 1...9 { shell.say("line \(n)\r\n") }
        shell.say("\u{1B}[H\u{1B}[2J$ ")
        shell.machine.resize(24, 6)
        #expect(shell.cursor == [2, 0])
        #expect(shell.machine.plane.strips[0].used == 1)
    }

    @Test func the_shell_gets_its_answers() {
        var shell = Shell()
        shell.machine.ground = (0x111111, 0xFFFFFF)
        shell.say("ab\u{1B}[6n\u{1B}[c\u{1B}]11;?\u{07}\u{1B}[?2026$p")
        #expect(shell.machine.takeAnswers() == "\u{1B}[1;3R\u{1B}[?62;22c\u{1B}]11;rgb:ffff/ffff/ffff\u{1B}\\\u{1B}[?2026;2$y")
        #expect(shell.machine.takeAnswers() == "")
    }

    @Test func old_words_are_read_in_the_width_they_were_written() async {
        // zsh 는 줄이 끝나지 않았을까 봐 % 를 찍고 폭만큼 띄운 뒤 덮어쓴다. 좁은 화면이 제 폭으로 읽으면 % 가 남는다
        let mark = "\u{1B}[7m%\u{1B}[0m" + String(repeating: " ", count: 99) + "\r \r\r\u{1B}[Jwork % "
        let console = Term.Console()
        await console.resize(20, 5)
        _ = await console.hear(mark, afresh: true, sized: .init(columns: 100, rows: 30), then: .init(columns: 20, rows: 5))
        #expect(await console.text(console.everything()).trimmingCharacters(in: .whitespacesAndNewlines) == "work %")
    }

    @Test func choosing_all_stops_at_the_last_word() {
        var shell = Shell(20, 5)
        shell.say("가\r\n나")
        #expect(shell.machine.everything.to == Term.Spot(line: 1, x: 20))
        #expect(Shell(20, 5).machine.everything.to.line == 0)
    }

    @Test func searching_reads_across_a_fold() {
        var shell = Shell(20, 4)
        shell.say("0123456789012345 Hello 세상\r\nhello")
        let found = shell.machine.find("hello")
        #expect(found.count == 2)
        #expect(found[0].from == .init(line: 0, x: 17) && found[0].to == .init(line: 1, x: 2))
        #expect(shell.machine.find("세상").first.map(shell.machine.text) == "세상")
        #expect(shell.machine.find("없음").isEmpty)
    }

    @Test func a_web_address_opens_and_a_period_does_not_join_it() {
        var shell = Shell(30, 4)
        shell.say("see (https://example.com/a_(b)/long/path). ok\r\n\u{1B}]8;;https://plop.test/\u{1B}\\here\u{1B}]8;;\u{1B}\\ \u{1B}]8;;file:///etc\u{07}no")
        #expect(shell.machine.link(at: .init(line: 1, x: 2))?.url.absoluteString == "https://example.com/a_(b)/long/path")
        #expect(shell.machine.link(at: .init(line: 0, x: 1)) == nil)
        #expect(shell.machine.link(at: .init(line: 2, x: 1))?.url.absoluteString == "https://plop.test/")
        #expect(shell.machine.link(at: .init(line: 2, x: 5)) == nil)
    }

    @Test func a_word_a_line_and_a_path_can_be_picked() {
        var shell = Shell(40, 3)
        shell.say("open src/app.swift 가나다 now")
        let machine = shell.machine
        #expect(machine.text(machine.word(at: .init(line: 0, x: 7))) == "src/app.swift")
        #expect(machine.text(machine.word(at: .init(line: 0, x: 22))) == "가나다")
        #expect(machine.text(machine.paragraph(at: 0)) == "open src/app.swift 가나다 now")
    }

    @Test func keys_follow_what_the_app_asked_for() {
        var modes = Term.Modes()
        #expect(Term.bytes(.up, [], in: modes) == "\u{1B}[A")
        modes.arrows = true
        #expect(Term.bytes(.up, [], in: modes) == "\u{1B}OA")
        #expect(Term.bytes(.right, .control, in: modes) == "\u{1B}[1;5C")
        #expect(Term.bytes(.tab, .shift, in: modes) == "\u{1B}[Z")
        #expect(Term.control("c") == "\u{3}" && Term.control(Term.latin("ㅊ")) == "\u{3}")
        #expect(Term.bytes(.press(0), x: 4, y: 2, in: modes) == nil)
        (modes.mouse, modes.exact) = (.press, true)
        #expect(Term.bytes(.press(0), x: 4, y: 2, in: modes) == "\u{1B}[<0;5;3M")
        #expect(Term.bytes(.release(0), x: 4, y: 2, in: modes) == "\u{1B}[<0;5;3m")
    }

    @Test func pasted_words_cannot_pretend_to_be_keys() {
        var modes = Term.Modes()
        #expect(Term.paste("a\nb\u{1B}[201~c", in: modes) == "a\rb[201~c")
        modes.wrapsPaste = true
        #expect(Term.paste("a\r\nb", in: modes) == "\u{1B}[200~a\rb\u{1B}[201~")
    }

    @Test func a_flood_of_text_is_read_quickly() {
        var shell = Shell(120, 40)
        let line = "\u{1B}[32m2026-01-01\u{1B}[0m build 가나다라 some/path/file.swift:12: warning\r\n"
        let flood = String(repeating: line, count: 256 * 1024 / line.utf8.count)
        let took = ContinuousClock().measure { for _ in 0..<4 { shell.say(flood) } }
        #expect(shell.machine.past.count <= Term.Machine.deepest + 1000)
        #expect(took < .seconds(4), "1MB: \(took)")
    }
}
