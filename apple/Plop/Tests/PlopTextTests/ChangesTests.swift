import PlopData
import Testing

@testable import PlopText

let patchText = """
diff --git a/src/shelf.swift b/src/shelf.swift
index 1111111..2222222 100644
--- a/src/shelf.swift
+++ b/src/shelf.swift
@@ -10,7 +10,8 @@ struct Shelf {
     let name: String
     var books: [Book] = []
 
-    func count() -> Int { books.count }
+    func count(sold: Bool) -> Int { books.count }
+    var isEmpty: Bool { books.isEmpty }
 
     func find(_ title: String) -> Book? {
         books.first { $0.title == title }
@@ -40,3 +41,3 @@
-- 목록처럼 보이는 줄
+- 목록처럼 보이는 새 줄
 끝
 진짜 끝
diff --git "a/\\352\\260\\200\\354\\235\\204.md" "b/\\352\\260\\200\\354\\235\\204.md"
new file mode 100644
--- /dev/null
+++ "b/\\352\\260\\200\\354\\235\\204.md"
@@ -0,0 +1,2 @@
+# 가을
+첫 줄
\\ No newline at end of file
diff --git a/old name.txt b/new name.txt
similarity index 100%
rename from old name.txt
rename to new name.txt
diff --git a/shelf.png b/shelf.png
index 3333333..4444444 100644
Binary files a/shelf.png and b/shelf.png differ
diff --git a/gone.bin b/gone.bin
deleted file mode 100644
Binary files a/gone.bin and /dev/null differ
"""

struct PatchReading {
    private let files = Patch(patchText).files

    @Test func files_names_and_counts() {
        #expect(files.map(\.path) == ["src/shelf.swift", "가을.md", "new name.txt", "shelf.png", "gone.bin"])
        #expect(files.map(\.added) == [3, 2, 0, 0, 0])
        #expect(files.map(\.removed) == [2, 0, 0, 0, 0])
        #expect(files.map(\.change) == [.changed, .added, .renamed, .changed, .removed])
        #expect(files.map(\.kind) == [.text, .text, .text, .picture, .binary])
        #expect(files[2].old == "old name.txt")
        #expect(files[0].name == "shelf.swift" && files[0].folder == "src")
    }

    @Test func line_numbers_follow_both_sides() {
        let lines = files[0].hunks[0].lines
        #expect(files[0].hunks[0].heading == "struct Shelf {")
        #expect(lines.map(\.old) == [10, 11, 12, 13, nil, nil, 14, 15, 16])
        #expect(lines.map(\.new) == [10, 11, 12, nil, 13, 14, 15, 16, 17])
    }

    @Test func a_removed_line_that_looks_like_a_header_is_still_a_line() {
        #expect(files[0].hunks[1].lines.first?.text == "- 목록처럼 보이는 줄")
        let sql = Patch("--- a/q.sql\n+++ b/q.sql\n@@ -1,2 +1,1 @@\n--- 설명\n select 1\n").files
        #expect(sql.count == 1 && sql[0].removed == 1 && sql[0].hunks[0].lines[0].text == "-- 설명")
    }

    @Test func only_the_changed_words_are_marked() {
        let lines = files[0].hunks[0].lines
        let word = { (l: Patch.Line) in l.words.map { String(decoding: Array(l.text.utf8)[$0], as: UTF8.self) } }
        #expect(word(lines[3]) == [])
        #expect(word(lines[4]) == ["sold: Bool"])
        #expect(WordMarks.compare("전혀 다른 말", "nothing alike").0.isEmpty)
        #expect(WordMarks.compare("값은 10 이다", "값은 12 이다").1 == [7..<9])
    }

    @Test func rows_side_by_side_keep_pairs_together() {
        let rows = ChangeRow.rows(files[0], beside: true)
        let pairs = rows.compactMap { row -> (String, String)? in if case .pair(_, let a, let b) = row { (a?.text ?? "∅", b?.text ?? "∅") } else { nil } }
        #expect(pairs[3].0.contains("count()") && pairs[3].1.contains("count(sold: Bool)"))
        #expect(pairs[4].0 == "∅" && pairs[4].1.contains("isEmpty"))
        #expect(Set(rows.map(\.id)).count == rows.count)
    }

    @Test func the_server_answer_keeps_files_whose_lines_did_not_come() {
        let patch = Patch(served: [
            "files": [["site": "앱", "path": "src/shelf.swift", "add": 3, "del": 2, "kind": "code", "say": "책을 세는 법을 바꿨어요"], ["site": "앱", "path": "big.txt", "add": 9000, "del": 1, "kind": "text"], ["site": "앱", "path": "lock.json", "add": 1, "del": 1, "gen": true]],
            "sites": [["name": "앱", "patch": .string(patchText), "cut": true]],
        ])
        #expect(patch.files.map(\.path) == ["src/shelf.swift", "big.txt", "lock.json"])
        #expect(patch.files[0].hunks.count == 2 && patch.files[0].say != nil && !patch.files[0].isCut)
        #expect(patch.files[1].hunks.isEmpty && patch.files[1].isCut && patch.files[2].isMade)
        #expect(ChangeRow.rows(patch.files[1], beside: false).count == 1)
    }

    @Test func broken_patches_do_not_crash() {
        for text in ["", "@@", "@@ -1 +1 @@", "@@ -a,b +c @@\n+x", "diff --git", "diff --git a b", "--- \n+++ \n@@ -1,99 +1,99 @@\n-", "diff --git \"a/\\", String(repeating: "@@ -1,1 +1,1 @@\n-a\n+b\n", count: 5_000)] { _ = Patch(text).files }
        for cut in stride(from: 0, to: patchText.utf8.count, by: 7) { _ = Patch(String(decoding: Array(patchText.utf8)[..<cut], as: UTF8.self)) }
    }

    @Test func a_huge_patch_is_read_quickly() {
        let body = (0..<100_000).map { $0 % 3 == 0 ? "-    let value\($0) = \($0) // 옛 값" : $0 % 3 == 1 ? "+    let value\($0 - 1) = \($0) // 새 값" : "     그대로인 줄 \($0)" }.joined(separator: "\n")
        let text = "diff --git a/big.swift b/big.swift\n--- a/big.swift\n+++ b/big.swift\n@@ -1,66667 +1,66667 @@\n" + body
        let clock = ContinuousClock(), start = clock.now
        let patch = Patch(text), read = clock.now
        let rows = ChangeRow.rows(patch.files[0], beside: true), spread = clock.now
        print("측정: 바뀐 줄 십만 줄 읽기 \(read - start), 펼치기 \(spread - read), 줄 \(rows.count)")
        #expect(patch.files[0].added > 30_000)
    }
}

struct AnsiReading {
    private func lines(_ pieces: String...) -> [String] {
        var a = Ansi()
        for p in pieces { a.add(p) }
        return a.plain.split(separator: "\n", omittingEmptySubsequences: false).map(String.init)
    }

    @Test func colours_become_shades() {
        var a = Ansi()
        a.add("\u{1B}[31m잘못\u{1B}[0m 보통 \u{1B}[1;34m덧말\u{1B}[m\u{1B}[90m흐림\u{1B}[38;5;240m회색\u{1B}[38;2;255;0;0m빨강")
        let line = a.chunks[0].lines[0]
        #expect(line.map(\.text) == ["잘못", " 보통 ", "덧말", "흐림회색", "빨강"])
        #expect(line.map(\.style.shade) == [.strong, .normal, .soft, .faint, .strong])
        #expect(line[2].style.bold)
    }

    @Test func progress_on_one_line_keeps_the_last() {
        #expect(lines("10%\r50%\r100%\n끝") == ["100%", "끝"])
        #expect(lines("하나\r\n둘\r\n") == ["하나", "둘", ""])
        #expect(lines("받는 중 1\n받는 중 2\n\u{1B}[2A\u{1B}[2K끝 1\n\u{1B}[2K끝 2\n") == ["끝 1", "끝 2", ""])
    }

    @Test func a_mark_cut_between_pieces_is_joined() {
        #expect(lines("앞\u{1B}[3", "1m뒤") == ["앞뒤"])
        #expect(lines("\u{1B}]8;;https://a.com\u{07}이름\u{1B}]8;;\u{07}") == ["이름"])
        #expect(lines("\u{1B}(B글\u{1B}=\u{08}") == ["글"])
    }

    @Test func old_lines_are_dropped_and_ids_stay() {
        var a = Ansi(most: 200)
        for i in 0..<1_000 { a.add("\(i)\n") }
        #expect(a.count <= 200)
        #expect(a.chunks.map(\.id) == a.chunks.map(\.id).sorted() && a.chunks[0].id > 10)
        #expect(a.plain.hasSuffix("999\n"))
    }

    @Test func a_long_log_is_read_quickly() {
        let line = "\u{1B}[90m12:00:01\u{1B}[0m \u{1B}[32mok\u{1B}[0m 책 한 권을 꽂았어요 /shelf/3\n"
        let text = String(repeating: line, count: 1_048_576 / line.utf8.count)
        var a = Ansi()
        let clock = ContinuousClock(), start = clock.now
        a.add(text)
        print("측정: 출력 \(text.utf8.count) 바이트 \(clock.now - start), 줄 \(a.count)")
        #expect(a.count <= 20_000)
    }
}
