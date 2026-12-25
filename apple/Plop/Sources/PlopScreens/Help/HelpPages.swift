import PlopData
import PlopDesign
import PlopStore
import SwiftUI

/// 할 수 있는 것. 누르면 홈의 쓰는 칸에 채워 두고 보내지는 않는다.
struct CanPage: View {
    @Environment(Plop.self) private var plop
    @Environment(\.go) private var go

    var body: some View {
        SettingPage(say("할 수 있는 것"), lead: say("누르면 작성칸에 채워 둬요")) {
            ForEach(Self.ideas, id: \.title) { group in
                SettingGroup(group.title) {
                    ForEach(group.lines, id: \.self) { line in
                        Row(line, action: { plop.hand(line, go) }) { EmptyView() } tail: { Glyph(.fill, pick(10, 12), .semibold).foregroundStyle(Tone.trace) }
                    }
                }
            }
        }
    }

    private static var ideas: [(title: String, lines: [String])] {
        [
            (say("일정 · 알림"), [say("금요일 3시에 도서관 책 반납 알려 줘"), say("이번 주 일정을 정리해 줘"), say("매일 아침 7시에 오늘 일정 알려 줘")]),
            (say("파일 · 사진"), [say("이 사진 속 표를 엑셀로 만들어 줘"), say("다운로드 폴더를 종류별로 정리해 줘"), say("이 PDF 를 세 줄로 줄여 줘")]),
            (say("글 · 조사"), [say("모임 안내문 초안 써 줘"), say("노트북 세 가지를 견줘 줘"), say("이 링크 읽고 중요한 것만 알려 줘")]),
            (
                say("만들기 · 고치기"),
                [say("간단한 출석 체크 웹페이지 만들어 줘"), say("내 앱에서 로그인 단추가 안 눌리는 것 고쳐 줘"), say("이 엑셀에 합계 칸 넣어 줘")]
            ),
        ]
    }
}

/// 이번 판에서 달라진 것.
struct NewPage: View {
    @Environment(\.openURL) private var open

    var body: some View {
        SettingPage(say("이번에 달라진 것")) {
            SettingGroup {
                LongRow(say("앱과 본체를 처음부터 새로 지었어요"), nil) {}
                LongRow(say("아이폰 하나에 컴퓨터를 여러 대 이을 수 있어요"), nil) {}
                LongRow(say("글자 크기와 언어를 앱 안에서 골라요"), nil) {}
            }
            HStack(spacing: 6) {
                Text(say("앱 \(Bundle.main.version)")).monospacedDigit()
                Text(verbatim: "·")
                Button(say("자세한 기록")) { Feedback.code.map { open($0.appending(path: "releases")) } }.buttonStyle(DimStyle())
            }
            .type(pick(12, 13))
            .foregroundStyle(Tone.faint)
            .padding(.horizontal, pick(2, 0))
            .padding(.top, pick(0, 12))
        }
    }
}

/// 말로 묻는다. 홈의 쓰는 칸에 넣어 plop 이 대답하게 한다.
struct AskHelp: View {
    @Environment(Plop.self) private var plop
    @Environment(\.go) private var go
    @State private var text = ""

    var body: some View {
        SettingGroup {
            HStack(spacing: Space.small) {
                Field($text, say("plop 쓰는 법을 물어보세요"), done: send)
                GlassButton(.send, say("묻기"), .main, size: .small, action: send).disabled(said.isEmpty)
            }
            .padding(.horizontal, Space.row)
            .padding(.vertical, Space.medium)
        }
    }

    private var said: String { text.trimmingCharacters(in: .whitespacesAndNewlines) }

    private func send() {
        guard !said.isEmpty else { return }
        plop.hand(say("plop 쓰는 법: \(said)"), go)
        text = ""
    }
}

private extension Plop {
    /// 글을 홈의 쓰는 칸에 넣고 홈으로 간다. 바로 보내지 않아 고쳐 쓸 수 있다.
    func hand(_ text: String, _ go: Go) {
        pens[.home].put(text)
        go(.home)
    }
}

/// 안 될 때 가 볼 곳.
struct FixPart: View {
    @Environment(Plop.self) private var plop
    @Environment(\.go) private var go

    var body: some View {
        if !plop.home.problems.isEmpty {
            SettingGroup(say("지금 고칠 것")) {
                ForEach(plop.home.problems) { problem in
                    LongRow(problem.text, nil, action: problem.fix == .now ? nil : { go(Self.place(problem.place)) }) {
                        if problem.fix == .now {
                            GlassButton(problem.fixLabel ?? say("고치기"), size: .small) { plop.fix(problem: problem.id) }
                        } else {
                            Glyph(.next, 11, .semibold).foregroundStyle(Tone.trace)
                        }
                    }
                }
            }
        }
        SettingGroup(say("이럴 때는")) {
            line(say("AI 가 답하지 않아요"), say("로그인이 풀렸는지 보고 다시 로그인해요"), .settings(.ai))
            line(say("일이 자꾸 멈춰요"), say("사용량을 다 썼는지, 언제 다시 차는지 봐요"), .settings(.usage))
            line(say("너무 자주 물어봐요"), say("묻지 않고 할 일을 정해요"), .settings(.permission))
            line(say("알림이 오지 않아요"), say("이 기기의 알림과 조용한 시간을 봐요"), .settings(.notice))
            line(say("폰과 이어지지 않아요"), say("이어 둔 기기를 보고 다시 이어요"), .settings(.phones))
            line(say("지운 것을 되찾고 싶어요"), say("최근에 지운 것은 얼마 동안 남아 있어요"), .trash)
            line(say("그래도 안 돼요"), say("무슨 일이 있었는지 모아 알려 줘요"), .settings(.report))
        }
    }

    private func line(_ title: String, _ about: String, _ place: Place) -> some View {
        LongRow(title, about, action: { go(place) }) { Glyph(.next, 11, .semibold).foregroundStyle(Tone.trace) }
    }

    private static func place(_ place: Problem.Place) -> Place {
        switch place {
        case .data: .settings(.storage)
        case .link: .settings(.phones)
        case .login: .settings(.ai)
        case .update: .settings(.update)
        case .perm: .settings(.permission)
        }
    }
}

nonisolated extension SettingItem {
    static var help: [SettingItem] {
        [
            SettingItem(.help, say("도움말"), say("사용법 처음 안내 문제 물어보기")),
            SettingItem(.about, at: "/can", say("할 수 있는 것"), say("예시 쓰는 법 사용법")),
            SettingItem(.about, at: "/new", say("이번에 달라진 것"), say("새 기능 새 판 업데이트")),
            SettingItem(.about, at: "/fix", say("안 될 때"), say("고장 멈춤 안 돼요 문제")),
        ]
    }
}
