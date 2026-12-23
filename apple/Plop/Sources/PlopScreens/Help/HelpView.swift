import PlopData
import PlopDesign
import PlopStore
import SwiftUI

/// 쓰는 법, 단축키, 안 될 때 갈 곳.
public struct HelpView: View {
    enum Part: String { case start, keys, fix }
    @Environment(\.shortcuts) private var shortcuts

    public init() {}

    public var body: some View {
        SettingsFrame(.help) {
            SettingParts(say("도움말"), parts) { part in
                AskHelp()
                switch part {
                case .start: StartPart()
                case .keys: KeysPart(groups: shortcuts)
                case .fix: FixPart()
                }
            }
        }
    }

    private var parts: [Choice<Part>] {
        [Choice(Part.start, say("쓰는 법"))] + (shortcuts.isEmpty ? [] : [Choice(.keys, say("단축키"))]) + [Choice(.fix, say("안 될 때"))]
    }
}

/// 말로 묻는다. 홈의 쓰는 칸에 넣어 plop 이 대답하게 한다.
private struct AskHelp: View {
    @Environment(Plop.self) private var plop
    @Environment(\.go) private var go
    @State private var text = ""

    var body: some View {
        SettingGroup {
            HStack(spacing: Space.small) {
                Field($text, say("plop 쓰는 법을 물어보세요"), done: send)
                GlassButton(.send, say("묻기"), .main, size: .small, action: send).disabled(said.isEmpty)
            }
            .padding(.horizontal, Space.card)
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

/// 처음 쓰는 사람이 알 것과 보내 볼 말.
private struct StartPart: View {
    @Environment(Plop.self) private var plop
    @Environment(\.go) private var go

    var body: some View {
        SettingGroup(say("처음이라면")) {
            step(say("홈에 한 줄 적어요"), say("알맞은 AI 를 골라 맡기고, 끝나면 결과를 알려 줘요"), .home)
            step(say("내 차례에 답해요"), say("허용이 필요하거나 고를 것이 있으면 여기에 모여요"), .turns)
            step(say("만든 것을 다시 봐요"), say("글, 그림, 사이트처럼 끝난 결과가 모두 있어요"), .made)
            step(say("하던 일은 작업실에 있어요"), say("일마다 스레드가 하나씩 생겨요. 이어서 말하면 이어서 해요"), .bench)
        }
        ForEach(Self.ideas, id: \.title) { group in
            SettingGroup(group.title) {
                ForEach(group.lines, id: \.self) { line in
                    LongRow(line, nil, action: { plop.hand(line, go) }) { Glyph(.write, 13).foregroundStyle(Tone.trace) }
                        .accessibilityHint(say("홈의 쓰는 칸에 넣어요"))
                }
            }
        }
    }

    private func step(_ title: String, _ about: String, _ place: Place) -> some View {
        LongRow(title, about, action: { go(place) }) { Glyph(.next, 11, .semibold).foregroundStyle(Tone.trace) }
    }

    private static var ideas: [(title: String, lines: [String])] {
        [
            (
                say("일을 맡겨 보세요"),
                [
                    say("다운로드 폴더의 파일을 종류별로 나눠 줘"), say("이 사진들로 소개 페이지를 만들어 줘"), say("회의 적은 것을 한 장으로 정리해 줘"),
                ]
            ),
            (say("찾아보게 해 보세요"), [say("이번 주말에 갈 만한 전시를 세 곳 찾아 줘"), say("공기 청정기 세 가지를 표로 견줘 줘")]),
            (say("저절로 하게 해 보세요"), [say("매일 아침 8시에 오늘 할 일을 알려 줘"), say("매주 금요일에 이번 주 한 일을 정리해 줘")]),
            (say("이어서 해 보세요"), [say("어제 하던 일 이어서 해 줘"), say("방금 만든 것에서 제목만 바꿔 줘")]),
        ]
    }
}

/// 안 될 때 가 볼 곳.
private struct FixPart: View {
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
        [SettingItem(.help, say("도움말"), say("사용법 단축키 처음 안내 문제 안 될 때 물어보기 예시"))]
    }
}

#Preview { HelpView().environment(\.shortcuts, Shortcuts.example).furnished(by: .sample) }
