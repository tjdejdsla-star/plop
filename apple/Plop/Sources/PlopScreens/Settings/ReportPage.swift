import PlopData
import PlopDesign
import PlopStore
import SwiftUI

/// 요즘 난 문제와 알리기. 보낼 글은 보내기 전에 모두 보이고, 올리는 것은 사람이 한다.
struct ReportPage: View {
    @Environment(Plop.self) private var plop

    var body: some View {
        SettingPage(say("문제 알리기")) {
            GearLoaded(plop.gear.checkup) { checkup in
                ProblemGroup(checkup: checkup)
                AskToFix(checkup: checkup)
            }
            DraftGroup()
        }
    }
}

private struct ProblemGroup: View {
    let checkup: Checkup
    @State private var isBusy = false
    @State private var showsText = false
    @Environment(Plop.self) private var plop
    @Environment(\.go) private var go

    var body: some View {
        SettingGroup(say("요즘 난 문제")) {
            if checkup.problems.isEmpty { Row(say("지금은 문제가 없어요")) }
            ForEach(checkup.problems) { problem in
                LongRow(problem.text, nil) {
                    if problem.fix == .now {
                        GlassButton(problem.fixLabel ?? say("고치기"), size: .small) {
                            plop.fix(problem: problem.id)
                            plop.gear.checkup.refresh()
                        }
                    } else {
                        GlassButton(say("열기"), size: .small) { go(problem.place.screen) }
                    }
                }
            }
            if !checkup.text.isEmpty {
                Row(showsText ? say("기록 접기") : say("기록 보기"), .text, action: { showsText.toggle() })
                if showsText { LogText(checkup.text) }
            }
        } tail: {
            if isBusy {
                PlopDesign.Mark.running
            } else {
                GlassButton(say("다시 살피기"), .retry, size: .small) {
                    isBusy = true
                    Task {
                        await plop.check()
                        isBusy = false
                    }
                }
            }
        }
        .here("problems")
    }
}

/// 길고 낱말마다 뜻이 있는 글. 카드 안에서 따로 구른다.
private struct LogText: View {
    private let text: String

    init(_ text: String) { self.text = text }

    var body: some View {
        ScrollView {
            Text(text).font(.system(.caption, design: .monospaced)).foregroundStyle(Tone.muted).textSelection(.enabled)
                .frame(maxWidth: .infinity, alignment: .leading)
        }
        .frame(maxHeight: 220)
        .fixedSize(horizontal: false, vertical: true)
        .padding(.horizontal, Space.card)
        .padding(.vertical, Space.medium)
    }
}

/// plop 의 AI 에게 고쳐 달라고 맡긴다. 새 스레드에 글만 넣어 두고, 보내는 것은 사람이 한다.
private struct AskToFix: View {
    let checkup: Checkup
    @Environment(Plop.self) private var plop
    @Environment(\.go) private var go

    var body: some View {
        SettingGroup {
            LongRow(
                say("AI 에게 고쳐 달라고 하기"),
                checkup.problems.isEmpty ? say("무엇이 이상한지 적을 새 스레드를 열어요") : say("지금 난 문제를 적은 새 스레드를 열어요. 보내기 전에 고쳐 쓸 수 있어요")
            ) {
                GlassButton(say("맡기기"), size: .small) {
                    let list = checkup.problems.map { "- \($0.text)" }.joined(separator: "\n")
                    plop.pens[.new()].put(list.isEmpty ? say("plop 에 문제가 있어요. 무엇이 잘못됐는지 살펴보고 고쳐 줘.\n\n") : say("plop 에 난 문제를 살펴보고 고쳐 줘.\n\(list)"))
                    go(.newThread())
                }
            }
        }
    }
}

// MARK: - 보낼 글

private struct DraftGroup: View {
    @State private var draft: ReportDraft?
    @State private var left: Set<String> = []
    @State private var opened: String?
    @State private var isBusy = false
    @Environment(Plop.self) private var plop
    @Environment(\.openURL) private var open

    var body: some View {
        SettingGroup(say("만든 사람에게 알리기"), hint: say("스레드의 내용, 파일 이름, 키는 넣지 않아요. 무엇이 담기는지 보내기 전에 모두 보이고, 올리기는 열린 화면에서 직접 눌러요.")) {
            if let draft {
                ForEach(draft.parts) { part in
                    // 스위치를 줄 단추 안에 두면 스위치를 눌러도 줄이 눌린다
                    HStack(spacing: 0) {
                        LongRow(part.title, nil, action: { withAnimation(Move.small) { opened = opened == part.id ? nil : part.id } }) { EmptyView() }
                            .accessibilityHint(say("누르면 내용을 보여요"))
                        Knob(say("\(part.title) 넣기"), Binding { !left.contains(part.id) } set: { pick(part.id, $0) }).padding(.trailing, Space.card)
                    }
                    if opened == part.id { LogText(part.text) }
                }
                HStack(spacing: Space.small) {
                    if isBusy { PlopDesign.Mark.running }
                    Spacer(minLength: 0)
                    GlassButton(say("복사"), .copy, size: .small) {
                        Sender.copy(draft.parts.filter { !left.contains($0.id) }.map { "\($0.title)\n\($0.text)" }.joined(separator: "\n\n"))
                        plop.remark(say("복사했어요"))
                    }
                    if let url = draft.url { GlassButton(say("GitHub 에 적기"), nil, .main, size: .small) { open(url) } }
                }
                .disabled(isBusy)
                .padding(.horizontal, Space.card)
                .padding(.vertical, Space.medium)
            } else {
                LongRow(say("보낼 글 만들기"), say("판 번호와 요즘 난 문제를 모아요")) {
                    if isBusy { PlopDesign.Mark.running } else { GlassButton(say("만들기"), size: .small) { Task { await make() } } }
                }
            }
        }
        .here("send")
    }

    private func pick(_ id: String, _ on: Bool) {
        if on { left.remove(id) } else { left.insert(id) }
        Task { await make() }
    }

    /// 뺀 것이 달라지면 여는 주소도 달라져 다시 받는다.
    private func make() async {
        isBusy = true
        let asked = left
        // 기다리는 동안 또 바꿨으면 뒤의 것이 답한다
        if let new = await plop.report(without: asked), draft == nil || asked == left {
            // 본체가 처음부터 빼 둔 덩어리는 여기서도 꺼진 채로 보인다
            if draft == nil { left = Set(new.parts.filter { !$0.isSent }.map(\.id)) }
            draft = new
        }
        isBusy = false
    }
}

extension Problem.Place {
    /// 이 문제를 고치는 화면.
    var screen: Place {
        switch self {
        case .data: .settings(.storage)
        case .link: .settings(.phones)
        case .login: .settings(.ai)
        case .update: .settings(.update)
        case .perm: .settings(.permission)
        }
    }
}

nonisolated extension SettingItem {
    static var report: [SettingItem] {
        [
            SettingItem(.report, at: "problems", say("요즘 난 문제"), say("오류 에러 기록 로그 고치기 점검")),
            SettingItem(.report, at: "send", say("만든 사람에게 알리기"), say("버그 신고 의견 보내기 GitHub")),
        ]
    }
}
