#if DEBUG
import SwiftUI

struct ButtonsPage: View {
    @State private var part = 0
    @State private var place = "a"

    var body: some View {
        Sheet {
            Sample("글 단추") {
                ForEach([GlassButton.Size.small, .regular, .big], id: \.self) { size in
                    GlassRow {
                        GlassButton("취소", size: size) {}
                        GlassButton("파일 열기", .folder, size: size) {}
                        GlassButton("보내기", .send, .main, size: size) {}
                    }
                }
            }
            Sample("쓸 수 없을 때") {
                GlassRow {
                    GlassButton("나중에") {}
                    GlassButton(.plus, "더하기") {}
                    GlassButton("시작하기", nil, .main) {}
                    GlassButton(.send, "보내기", .main) {}
                }
                .disabled(true)
            }
            Sample("같은 너비로") {
                GlassRow(gap: 10) {
                    GlassButton("고칠 곳 말하기", size: .big, wide: true) {}
                    GlassButton("이대로 받기", .check, .main, size: .big, wide: true) {}
                }
            }
            Sample("그림 단추와 묶음") {
                HStack(spacing: 14) {
                    GlassRow {
                        GlassButton(.back, "뒤로") {}
                        GlassButton(.dots, "더 보기") {}
                        GlassButton(.send, "보내기", .main) {}
                    }
                    GlassGroup {
                        GlassButton(.search, "찾기", keys: "⌘K") {}
                        GlassButton(.share, "내보내기") {}
                        GlassButton(.write, "새로 쓰기") {}
                    }
                }
            }
            Sample("구획 고르기") {
                Chooser($part, [Choice(0, "대화"), Choice(1, "파일", count: 12), Choice(2, "기억")])
                Chooser($place, [Choice("a", "이번 주"), Choice("b", "이번 달"), Choice("c", "모두")], wide: true)
            }
        }
    }
}

struct MarksPage: View {
    @State private var count = 7

    var body: some View {
        Sheet {
            Sample("줄 표시") {
                VStack(alignment: .leading, spacing: 6) {
                    ForEach([(Mark.turn, "내 차례"), (.running, "하는 중"), (.fresh, "새 결과"), (.waiting, "기다림")], id: \.1) { mark, name in
                        HStack(spacing: 10) {
                            mark
                            Text(name).type(.row).foregroundStyle(Tone.text)
                        }
                    }
                }
            }
            Sample("AI") {
                HStack(spacing: 24) {
                    ForEach(Engine.allCases, id: \.self) { engine in
                        VStack(spacing: 8) {
                            EngineDot(engine, side: 12)
                            Text(engine.name).type(.tag, .regular).foregroundStyle(Tone.faint)
                        }
                    }
                }
                EngineDots([.claude, .gemini, .codex])
            }
            Sample("개수") {
                HStack(spacing: 14) {
                    Badge(count, turn: true)
                    Badge(128, turn: true)
                    Badge(4)
                    Badge(36)
                }
            }
            Sample("얼마나 했는지") {
                HStack(spacing: 18) {
                    ForEach([0, 0.3, 0.72, 1], id: \.self) { ProgressRing($0) }
                    ProgressRing(0.45, side: 34)
                }
                Steps(done: 2, of: 5, running: true)
                Steps(done: 5, of: 5)
            }
            Sample("생각하는 중") { ThinkingDots() }
        }
    }
}

struct ListPage: View {
    @State private var chosen = 1
    private let rows: [(String, String, Mark, String)] = [
        ("소개문 쓰기", "두 갈래로 써 봤어요. 하나를 골라 주세요", .turn, "방금"),
        ("작품 배치도 그리기", "안쪽 벽에 큰 그림을 놓는 중", .running, "2분"),
        ("초대장 문구 정리", "세 문장으로 줄였어요", .fresh, "오후 2:10"),
        ("인쇄소 견적 비교", "답장을 기다리고 있어요", .waiting, "어제"),
        ("관람 안내 녹음", "글로 옮겨 두었어요", .none, "12월 19일"),
    ]

    var body: some View {
        Sheet(width: 420) {
            VStack(alignment: .leading, spacing: 4) {
                SectionHead("오늘", count: rows.count) { GlassButton(.plus, "새 스레드", size: .small) {} }
                    .padding(.horizontal, 12)
                VStack(spacing: 2) {
                    ForEach(rows.indices, id: \.self) { index in
                        let row = rows[index]
                        Row(row.0, sub: row.1, mark: row.2, note: row.3, chosen: chosen == index) { chosen = index }
                    }
                }
                .dropSelection()
                .feel(chosen)
            }
            VStack(alignment: .leading, spacing: 4) {
                SectionHead("프로젝트").padding(.horizontal, 12)
                VStack(spacing: 2) {
                    ForEach([("작은 전시회", 10), ("제주 여행", 11), ("책 모임", 12)], id: \.1) { name, id in
                        Row(name, .project, chosen: chosen == id) { chosen = id } tail: { Badge(id == 10 ? 2 : 0, turn: true) }
                    }
                }
                .dropSelection()
                .denseRows()
            }
        }
        .task { await walk() }
    }

    /// `-move YES` 로 켜면 고른 자리를 혼자 옮겨 다닌다. 움직임을 영상으로 살필 때 쓴다.
    private func walk() async {
        guard UserDefaults.standard.bool(forKey: "move") else { return }
        for step in 0..<40 {
            try? await Task.sleep(for: .seconds(0.7))
            chosen = [3, 0, 2, 4, 1][step % 5]
        }
    }
}

struct SettingsPage: View {
    @State private var bell = true
    @State private var night = false
    @State private var language = "ko"
    @State private var asking = true
    @State private var tone = 0

    var body: some View {
        Sheet {
            Sample("알림과 화면") {
                Rows(icons: true) {
                    SwitchRow("알림 받기", $bell, .bell, sub: "내 차례와 끝난 일만 알려요")
                    SwitchRow("밤에는 조용히", $night, .mute)
                    ValueRow("언어", $language, [Choice("ko", "한국어"), Choice("en", "English")], .talk)
                    Row("화면 및 소리", .sun, note: "자동", opens: true, action: {})
                }
            }
            Sample("저장") {
                Rows {
                    Row("받아 둔 파일", note: "1.2GB", opens: true, action: {})
                    Row("모두 지우기", action: { asking = true })
                        .confirm($asking, "지우면 되돌릴 수 없어요", yes: "지우기") {}
                }
                Hint("보관한 스레드는 30일 뒤에 지워져요")
            }
            Sample("밝기") { Chooser($tone, [Choice(0, "자동"), Choice(1, "밝게"), Choice(2, "어둡게")], wide: true) }
        }
    }
}

struct SplitPage: View {
    @State private var chosen = 0

    var body: some View {
        #if os(macOS)
        Split("gallery", width: 280, range: 224...410) {
            ListPage().background(Tone.side)
        } main: {
            TalkPage()
        }
        #else
        ListPage()
        #endif
    }
}
#endif
