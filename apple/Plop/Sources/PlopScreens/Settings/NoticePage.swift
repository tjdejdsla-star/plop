import PlopData
import PlopDesign
import PlopStore
import SwiftUI

/// 무엇을 언제 알리나.
struct NoticePage: View {
    @Environment(Plop.self) private var plop

    var body: some View {
        SettingPage(say("알림")) {
            DeviceNotice()
            if let notice = plop.settings.notice {
                NoticeTimes(notice: notice)
                NoticeLooks(notice: notice)
                QuietPlaces(notice: notice)
                TestNotice(notice: notice)
            } else {
                Rows { SkeletonRows(4) }
            }
        }
    }
}

/// 알릴 것마다 언제 알릴지, 그리고 조용한 시간.
private struct NoticeTimes: View {
    let notice: Notice
    @Environment(Plop.self) private var plop

    var body: some View {
        SettingGroup(say("알릴 때"), hint: say("내 차례는 늘 알려요. 조용한 시간에도 와요.")) {
            ValueRow(say("끝난 일"), Binding { notice.done } set: { plop.set(notice: .done($0)) }, whens).here("done")
            ValueRow(say("멈춘 일과 문제"), Binding { notice.problem } set: { plop.set(notice: .problem($0)) }, whens).here("problem")
            ValueRow(say("새 소식"), Binding { notice.news } set: { plop.set(notice: .news($0)) }, whens).here("news")
            SwitchRow(
                say("다른 곳에서 시킨 AI 의 일"), Binding { notice.tellsOutside } set: { plop.set(notice: .tellsOutside($0)) },
                sub: say("터미널이나 다른 앱에서 하던 일이 끝나도 알려요")
            )
            .here("outside")
        }
        SettingGroup {
            ValueRow(say("조용한 시간"), Binding { notice.quiet } set: { plop.set(notice: .quiet($0)) }, spans).here("quiet")
        }
    }

    private var whens: [Choice<Notice.When>] { Notice.When.allCases.map { Choice($0, $0.name) } }

    private var spans: [Choice<String?>] {
        [Choice(nil, say("끄기"))] + (Notice.spans + [notice.quiet].compactMap(\.self).filter { !Notice.spans.contains($0) }).map { Choice($0, Self.words($0)) }
    }

    /// "23:00-07:00" 을 "오후 11시~오전 7시"로. 폰의 한 줄에 들어가게 짧게 적는다.
    private static func words(_ span: String) -> String {
        let hours = span.split(separator: "-").compactMap { $0.split(separator: ":").first.flatMap { Int($0) } }
        let times = hours.compactMap { Calendar.current.date(bySettingHour: $0, minute: 0, second: 0, of: .now)?.formatted(.dateTime.hour()) }
        return times.count == 2 ? "\(times[0])~\(times[1])" : span
    }
}

/// 알림이 어떻게 보이고 들리는지.
private struct NoticeLooks: View {
    let notice: Notice
    @Environment(Plop.self) private var plop

    var body: some View {
        SettingGroup(say("보이고 들리는 방식")) {
            ValueRow(
                say("소리"), Binding { notice.sound } set: { plop.set(notice: .sound($0)) }, Notice.Sound.allCases.map { Choice($0, $0.name) }
            )
            .here("sound")
            SwitchRow(
                say("잠금 화면에서 내용 가리기"), Binding { notice.hides } set: { plop.set(notice: .hides($0)) }, sub: say("누구의 무슨 일인지 적지 않아요")
            )
            .here("hide")
            SwitchRow(
                say("같은 스레드끼리 모으기"), Binding { notice.folds } set: { plop.set(notice: .folds($0)) }, sub: say("한 스레드의 알림을 한 줄로 모아요")
            )
            .here("fold")
            if notice.news != .off {
                ValueRow(
                    say("새 소식 묶기"), Binding { notice.view } set: { plop.set(notice: .view($0)) },
                    Notice.View.allCases.map { Choice($0, $0.name) }
                )
                .here("view")
            }
        }
    }
}

/// 알림을 꺼 둔 프로젝트와 스레드.
private struct QuietPlaces: View {
    let notice: Notice
    @Environment(Plop.self) private var plop
    @State private var isAdding = false

    var body: some View {
        SettingGroup(say("조용히 둔 곳"), hint: say("이곳에서는 내 차례일 때만 알려요.")) {
            ForEach(notice.mutedProjects, id: \.self) { name in
                row(name) { plop.mute(project: name, false) }
            }
            ForEach(notice.mutedThreads, id: \.self) { id in
                row(plop.threads.bench.value?.first { $0.id == id }?.title ?? say("스레드 \(id)")) { plop.mute(thread: id, false) }
            }
            if notice.mutedProjects.isEmpty, notice.mutedThreads.isEmpty { Row(say("없어요")) }
        } tail: {
            if !free.isEmpty {
                GlassButton(.plus, say("프로젝트 더하기"), size: .small) { isAdding = true }
                    .popup($isAdding) { MenuList(free.map { name in MenuItem(name) { plop.mute(project: name, true) } }) }
            }
        }
        .here("muted")
        .task { await plop.projects.cards.watch() }
        .task { await plop.threads.bench.watch() }
    }

    private var free: [String] { (plop.projects.cards.value ?? []).map(\.name).filter { !notice.mutedProjects.contains($0) } }

    private func row(_ name: String, open: @escaping () -> Void) -> some View {
        Row(name) {} tail: { GlassButton(say("다시 알리기"), size: .small, action: open) }
    }
}

private struct TestNotice: View {
    let notice: Notice
    @Environment(Plop.self) private var plop

    var body: some View {
        SettingGroup {
            Row(say("시험 알림"), sub: notice.canTest ? say("이어 둔 아이폰에 하나 보내 봐요") : notice.line) {} tail: {
                GlassButton(say("보내기"), size: .small) { plop.testPush() }.disabled(!notice.canTest)
            }
        }
        .here("test")
    }
}

nonisolated extension SettingItem {
    static var notice: [SettingItem] {
        [
            SettingItem(.notice, at: "device", say("이 기기에서 알림 받기"), say("푸시 허용 켜기 끄기")),
            SettingItem(.notice, at: "done", say("끝난 일 알림"), say("완료 결과 언제")),
            SettingItem(.notice, at: "problem", say("멈춘 일과 문제 알림"), say("오류 실패")),
            SettingItem(.notice, at: "news", say("새 소식 알림"), say("뉴스 보고 소식")),
            SettingItem(.notice, at: "outside", say("다른 곳에서 시킨 AI 의 일"), say("터미널 외부 바깥 작업 알림")),
            SettingItem(.notice, at: "quiet", say("조용한 시간"), say("방해 금지 밤 새벽 집중")),
            SettingItem(.notice, at: "sound", say("알림 소리"), say("무음 진동")),
            SettingItem(.notice, at: "hide", say("잠금 화면에서 내용 가리기"), say("미리 보기 숨기기 비밀")),
            SettingItem(.notice, at: "fold", say("같은 스레드끼리 모으기"), say("묶기 그룹")),
            SettingItem(.notice, at: "muted", say("조용히 둔 곳"), say("음소거 프로젝트 스레드 끄기")),
            SettingItem(.notice, at: "test", say("시험 알림"), say("테스트 푸시")),
        ]
    }
}

#Preview { SettingView(.notice).furnished(by: .sample) }
