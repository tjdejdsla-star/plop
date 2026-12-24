#if os(macOS)
import PlopData
import PlopDesign
import PlopStore
import SwiftUI

/// 새 자동화: 한 줄로 말하거나 예시를 눌러 고쳐 쓴다.
struct BookingStart: View {
    @Environment(Plop.self) private var plop
    @Environment(\.go) private var go
    @State private var text = ""
    @State private var isTyping = false
    @State private var isMaking = false
    /// 손으로 고른 때. nil 이면 적은 말에서 읽는다.
    @State private var when: WhenDraft?
    @State private var more = BookingMore()
    @State private var draft: BookingDraft?
    @AppStorage(Taste.Key.manner) private var manner = Taste.Manner.detail

    var body: some View {
        DeskDoc(say("새 자동화")) {
            field
            if !said.isEmpty { read }
            DeskRows(sayOne("예시")) {
                ForEach(shown, id: \.name) { idea in
                    Button { (text, isTyping) = (idea.text, true) } label: {
                        HStack(spacing: 0) {
                            Text(idea.name).type(14, .medium).lineLimit(1).frame(width: 128, alignment: .leading)
                            Text(idea.text).type(13).foregroundStyle(Tone.muted).lineLimit(1)
                            Spacer(minLength: 0)
                        }
                        .padding(.horizontal, 16)
                        .frame(minHeight: 46)
                    }
                    .buttonStyle(DeskStyle(radius: 0, ink: Tone.text))
                }
            }
            if manner == .detail { DeskRows { DeskGo { go(.plan(PlanView.new)) } label: { Text(say("하나씩 정해서 기능 붙이기")).type(14, .medium) } } }
        }
        .onAppear { isTyping = true }
        .task { await plop.projects.cards.watch() }
        .task { await plop.settings.engines.watch() }
        .task(id: form) { await look() }
    }

    /// 간단히 볼 때는 앞의 몇 가지만.
    private var shown: [(name: String, text: String)] {
        let all = [
            (say("아침 브리핑"), say("매일 아침 8시에 오늘 일정과 날씨 정리해 줘")), (say("메일 요약"), say("평일 오후 5시에 오늘 온 메일 중 답해야 할 것만 추려 줘")),
            (say("주간 돌아보기"), say("매주 일요일 저녁 8시에 이번 주 한 일과 다음 주 할 일 정리해 줘")), (say("구독 점검"), say("매월 1일 아침 9시에 이번 달 나갈 구독과 결제 정리해 줘")),
            (say("깨진 시험 보기"), say("평일 아침 9시에 깨진 시험이 있으면 까닭 찾아 고쳐 줘")), (say("변경 기록"), say("매주 금요일 오후 5시에 이번 주 바뀐 것을 변경 기록으로 써 줘")),
        ]
        return manner == .detail ? all : Array(all.prefix(4))
    }

    private var said: String { text.trimmingCharacters(in: .whitespacesAndNewlines) }

    private var form: API.BookingForm {
        var form = API.BookingForm(said, when: when?.words)
        more.fill(&form)
        return form
    }

    private var field: some View {
        VStack(alignment: .trailing, spacing: 6) {
            Editor($text, say("매일 아침 8시에 오늘 일정 정리해 줘"), lines: 2...8, step: .body, focus: $isTyping, send: make).disabled(isMaking)
            DeskSend(say("만들기"), isEmpty: said.isEmpty, isBusy: isMaking, action: make)
        }
        .padding(EdgeInsets(top: 16, leading: 18, bottom: 10, trailing: 10))
        .deskField()
    }

    /// 적은 말을 어떻게 알아들었는지와, 말에 없는 것을 더 정하는 자리.
    @ViewBuilder private var read: some View {
        DeskRows {
            WhenRow(words: draft?.when ?? say("고르지 않음"), now: when ?? WhenDraft()) { new in
                when = new
                return true
            }
            if let what = draft?.what { DeskTell(say("하는 일"), what) }
            ForEach([draft?.until, draft?.tell, draft?.asks].compactMap(\.self), id: \.self) { DeskTell($0).foregroundStyle(Tone.muted) }
        }
        DeskFold(say("더 정하기")) { BookingStartMore(more: $more) }
    }

    /// 치다가 잠깐 멈추면 어떻게 알아들었는지 물어본다.
    private func look() async {
        guard !said.isEmpty else { return (draft, when) = (nil, nil) }
        try? await Task.sleep(for: .milliseconds(350))
        guard !Task.isCancelled else { return }
        let new = try? await plop.auto.preview(form)
        if !Task.isCancelled { draft = new }
    }

    /// 때가 든 말은 바로 예약으로, 아니면 홈에서 맡긴 것처럼 plop 이 알아서 만든다.
    private func make() {
        guard !said.isEmpty, !isMaking else { return }
        isMaking = true
        let form = form
        Task {
            defer { isMaking = false }
            do throws(Fault) {
                _ = try await plop.auto.preview(form)
            } catch {
                guard case .refused(400, _) = error else { return plop.remark(say("지금은 만들지 못했어요")) }
                plop.send(Line(form.text))
                text = ""
                plop.remark(say("plop 에게 맡겼어요"))
                return go(.home)
            }
            guard let new = await plop.add(booking: form) else { return }
            (text, when, more) = ("", nil, BookingMore())
            plop.remark(say("만들었어요"))
            go(.booking(new.id))
        }
    }
}

private struct BookingStartMore: View {
    @Binding var more: BookingMore
    @Environment(Plop.self) private var plop

    var body: some View {
        DeskChoice(sayOne("프로젝트"), $more.project, [Choice(nil, say("없음"))] + (plop.projects.cards.value ?? []).map { Choice($0.name, $0.name) })
        DeskChoice(say("맡는 AI"), $more.engine, [Choice(nil, say("알아서"))] + engines.map { Choice($0.id, $0.name) })
        DeskSwitch(say("조용히 하기"), $more.isQuiet, note: say("알릴 것이 없으면 알림을 보내지 않아요"))
        DeskSwitch(say("한 스레드에 이어서"), $more.keepsThread, note: say("차례마다 새 스레드를 만들지 않아요"))
        DeskChoice(say("몇 번까지"), $more.most, [0, 1, 3, 5, 10, 30, 100].map { Choice($0, $0 == 0 ? say("계속") : say("\($0)번")) })
        DeskSwitch(say("끝나는 날 정하기"), $more.ends)
        if more.ends {
            DeskFact(say("끝나는 날")) {
                DatePicker(say("끝나는 날"), selection: $more.until, in: Date.now..., displayedComponents: .date).labelsHidden().datePickerStyle(.field)
            }
        }
    }

    private var engines: [PlopData.Engine] { plop.settings.engines.value?.all.filter(\.canWork) ?? [] }
}
#endif
