import PlopData
import PlopDesign
import PlopStore
import SwiftUI

/// 무엇을 언제 알리나.
struct NoticePage: View {
    @Environment(Plop.self) private var plop

    var body: some View {
        SettingPage(Place.Setting.notice.title) {
            DeviceNotice()
            if let notice = plop.settings.notice {
                EveryDevice(notice: notice)
                TestNotice(notice: notice)
                SettingFold(holding: pick(["news"], []) + ["fold", "view", "muted"]) {
                    NoticeFolds(notice: notice)
                    QuietPlaces(notice: notice)
                }
            } else {
                NoticeWait()
            }
        }
    }
}

/// 본체의 첫 소식을 기다리는 자리. 오래 오지 않으면 다시 시도할 수 있다.
private struct NoticeWait: View {
    @State private var tries = 0
    @State private var isLate = false
    @Environment(Plop.self) private var plop

    var body: some View {
        Group {
            if isLate {
                MissedRow(words: say("공통 설정을 불러오지 못했어요"), isBusy: false) {
                    isLate = false
                    tries += 1
                    plop.wake(isNewPath: true)
                }
            } else {
                Rows { SkeletonRows(4) }.padding(.top, SettingGap.plain)
            }
        }
        .task(id: tries) {
            try? await Task.sleep(for: .seconds(3))
            isLate = !Task.isCancelled
        }
    }
}

/// 모든 기기가 함께 따르는 것.
private struct EveryDevice: View {
    let notice: Notice
    @Environment(Plop.self) private var plop

    var body: some View {
        SettingGroup(say("모든 기기"), hint: say("조용한 시간에도 내 차례와 예약한 알림은 받아요.")) {
            ValueRow(say("끝난 일과 보고"), Binding { notice.done } set: { plop.set(notice: .done($0)) }, whens).here("done")
            ValueRow(say("멈춘 일과 문제"), Binding { notice.problem } set: { plop.set(notice: .problem($0)) }, whens).here("problem")
            if !Taste.isMac { NewsWhen(notice: notice) }
            ValueRow(say("조용한 시간"), Binding { notice.quiet } set: { plop.set(notice: .quiet($0)) }, spans).here("quiet")
            ValueRow(say("알림 소리"), Binding { notice.sound } set: { plop.set(notice: .sound($0)) }, Notice.Sound.allCases.map { Choice($0, $0.name) })
                .here("sound")
            SwitchRow(say("잠금 화면에서 내용 가리기"), Binding { notice.hides } set: { plop.set(notice: .hides($0)) }).here("hide")
            SwitchRow(
                say("외부 AI 작업 알림"), Binding { notice.tellsOutside } set: { plop.set(notice: .tellsOutside($0)) }, sub: say("터미널과 다른 앱에서 시작한 작업")
            )
            .here("outside")
        }
    }

    private var whens: [Choice<Notice.When>] { Notice.When.allCases.map { Choice($0, $0.name) } }

    private var spans: [Choice<String?>] {
        [Choice(nil, say("끔"))] + (Notice.spans + [notice.quiet].compactMap(\.self).filter { !Notice.spans.contains($0) }).map { Choice($0, Self.words($0)) }
    }

    /// "23:00-07:00" 을 "23~7시"로.
    private static func words(_ span: String) -> String {
        let hours = span.split(separator: "-").compactMap { $0.split(separator: ":").first.flatMap { Int($0) } }
        return hours.count == 2 ? say("\(String(hours[0]))~\(String(hours[1]))시") : span
    }
}

private struct NewsWhen: View {
    let notice: Notice
    @Environment(Plop.self) private var plop

    var body: some View {
        ValueRow(say("새 소식"), Binding { notice.news } set: { plop.set(notice: .news($0)) }, Notice.When.allCases.map { Choice($0, $0.name) }).here("news")
    }
}

private struct TestNotice: View {
    let notice: Notice
    @State private var said: String?
    @State private var isSending = false
    @Environment(Plop.self) private var plop

    var body: some View {
        #if os(macOS)
        SettingGroup {
            Row(say("시험 알림"), sub: hint) { EmptyView() } tail: {
                GlassButton(isSending ? say("발송 중…") : say("보내기"), size: .small, action: send).disabled(!notice.canTest || isSending)
            }
        }
        .here("test")
        #else
        SettingGroup(hint: hint, icons: true) {
            Row(isSending ? say("시험 알림 발송 중…") : say("시험 알림 보내기"), action: send) { RowIcon(.ring) } tail: {
                if isSending { ProgressView() }
            }
            .disabled(!notice.canTest || isSending)
            .opacity(notice.canTest ? 1 : 0.5)
        }
        .here("test")
        #endif
    }

    private func send() {
        (isSending, said) = (true, nil)
        Task {
            said = await plop.testPush()
            isSending = false
        }
    }

    private var hint: String {
        if let said { return said }
        if notice.canTest { return say("연결된 모든 수신 기기로 보내요.") }
        return Taste.isMac ? say("푸시 설정과 기기 연결을 확인해 주세요.") : say("Mac에서 푸시 설정과 기기 연결을 확인해 주세요.")
    }
}

/// 알림을 묶는 방식.
private struct NoticeFolds: View {
    let notice: Notice
    @Environment(Plop.self) private var plop

    var body: some View {
        SettingGroup {
            if Taste.isMac { NewsWhen(notice: notice) }
            SwitchRow(say("같은 스레드끼리 모으기"), Binding { notice.folds } set: { plop.set(notice: .folds($0)) }).here("fold")
            if notice.news != .off {
                ValueRow(say("새 소식 묶기"), Binding { notice.view } set: { plop.set(notice: .view($0)) }, Notice.View.allCases.map { Choice($0, $0.name) })
                    .here("view")
            }
        }
    }
}

/// 알림을 꺼 둔 프로젝트와 스레드.
private struct QuietPlaces: View {
    let notice: Notice
    @Environment(Plop.self) private var plop

    var body: some View {
        SettingGroup(say("조용히 둔 곳"), hint: say("이곳에서는 내 차례일 때만 알려요.")) {
            ForEach(notice.mutedProjects, id: \.self) { name in
                row(name) { plop.mute(project: name, false) }
            }
            ForEach(notice.mutedThreads, id: \.self) { id in
                row(plop.threads.bench.value?.first { $0.id == id }?.title ?? say("스레드 \(id)")) { plop.mute(thread: id, false) }
            }
            if !free.isEmpty {
                Menu {
                    ForEach(free, id: \.self) { name in Button(name) { plop.mute(project: name, true) } }
                } label: {
                    Row(say("프로젝트 더하기"), .plus)
                }
                .menuStyle(.button)
                .buttonStyle(.plain)
                .menuIndicator(.hidden)
            }
        }
        .here("muted")
        .task { await plop.projects.cards.watch() }
        .task { await plop.threads.bench.watch() }
    }

    private var free: [String] { (plop.projects.cards.value ?? []).map(\.name).filter { !notice.mutedProjects.contains($0) } }

    private func row(_ name: String, open: @escaping () -> Void) -> some View {
        Row(name) { EmptyView() } tail: { GlassButton(say("다시 알리기"), size: .small, action: open) }
    }
}

nonisolated extension SettingItem {
    static var notice: [SettingItem] {
        [
            SettingItem(.notice, at: "device", say("받을 알림"), say("푸시 허용 켜기 끄기 이 기기에서 알림 받기 배지 수신")),
            SettingItem(.notice, at: "done", say("끝난 일과 보고"), say("완료 결과 언제")),
            SettingItem(.notice, at: "problem", say("멈춘 일과 문제"), say("오류 실패")),
            SettingItem(.notice, at: "news", say("새 소식"), say("뉴스 보고 소식")),
            SettingItem(.notice, at: "outside", say("외부 AI 작업 알림"), say("터미널 바깥 작업 알림")),
            SettingItem(.notice, at: "quiet", say("조용한 시간"), say("방해 금지 밤 새벽 집중")),
            SettingItem(.notice, at: "sound", say("알림 소리"), say("무음 진동")),
            SettingItem(.notice, at: "hide", say("잠금 화면에서 내용 가리기"), say("미리 보기 숨기기 비밀 잠금 화면 알림")),
            SettingItem(.notice, at: "fold", say("같은 스레드끼리 모으기"), say("묶기 그룹")),
            SettingItem(.notice, at: "muted", say("조용히 둔 곳"), say("음소거 프로젝트 스레드 끄기")),
            SettingItem(.notice, at: "test", say("시험 알림 보내기"), say("테스트 푸시")),
        ]
    }
}

#Preview { SettingView(.notice).furnished(by: .sample) }
