import PlopData
import PlopDesign
import PlopStore
import SwiftUI

/// 예약 하나를 보고 고치거나, 새로 만드는 자리.
public struct BookingView: View {
    private let id: Int?
    @Environment(Plop.self) private var plop
    @Environment(\.leave) private var leave

    /// nil 이면 새 예약.
    public init(_ id: Int?) { self.id = id }

    public var body: some View {
        let booking = plop.auto.bookings.first { $0.id == id }
        Leaf(id == nil ? say("새 예약") : sayOne("예약"), width: Extent.reading) {
            if id == nil {
                BookingNew()
            } else if let booking {
                BookingPage(booking: booking).id(booking.id)
            } else if plop.reach == .joining {
                LinesWait()
            } else {
                Blank(say("이 예약은 이제 없어요"), .auto, sub: say("끝났거나 지웠어요")).frame(maxHeight: .infinity, alignment: .top)
            }
        } tail: {
            if let booking {
                BarMenu(.dots, say("더 보기")) {
                    [[
                        MenuItem(say("지금 한 번 하기"), .retry) { plop.press(booking: booking.id, .run) },
                        MenuItem(say("지우기"), .trash) {
                            plop.press(booking: booking.id, .cancel)
                            leave?()
                        },
                    ]]
                }
            }
        }
        .task { await plop.projects.cards.watch() }
        .task { await plop.settings.engines.watch() }
    }
}

// MARK: - 새로 만들기

private struct BookingNew: View {
    @Environment(Plop.self) private var plop
    @Environment(\.go) private var go
    @State private var text = ""
    @State private var isTyping = false
    @State private var byHand = false
    @State private var rhythm = Rhythm.first
    @State private var more = BookingMore()
    @State private var draft: BookingDraft?
    @State private var problem: String?
    @State private var ideas: [BookingIdeas] = []
    @State private var isMaking = false

    var body: some View {
        Column(width: Extent.reading, gap: Space.group) {
            VStack(alignment: .leading, spacing: Space.small) {
                BookingWords(text: $text, isTyping: $isTyping, hint: byHand ? say("무엇을 할까요") : say("매일 아침 7시에 오늘 날씨 알려 줘"))
                if draft == nil { Hint(problem ?? say("언제 무엇을 할지 한 줄로 적으면 plop 이 읽어요")) }
            }
            if let draft { BookingRead(draft: draft) }
            Rows {
                SwitchRow(say("때를 직접 고르기"), $byHand)
                if byHand { RhythmPick(rhythm: $rhythm) }
            }
            if text.isEmpty { BookingIdeaList(ideas: ideas) { text = $0 } } else { BookingMoreRows(more: $more, picksEngine: true) }
        }
        .bottomBar {
            GlassButton(isMaking ? say("만드는 중") : say("예약하기"), nil, .main, size: .big, wide: true, action: make)
                .disabled(draft == nil || isMaking)
                .frame(maxWidth: Extent.reading)
                .padding(.horizontal, Space.side)
                .padding(.bottom, Space.medium)
        }
        .onAppear { isTyping = true }
        .task { ideas = await plop.auto.ideas() }
        .task(id: form) { await read() }
    }

    private var form: API.BookingForm {
        var form = API.BookingForm(text.trimmingCharacters(in: .whitespacesAndNewlines), when: byHand ? rhythm.words : nil)
        more.fill(&form)
        return form
    }

    /// 치다가 잠깐 멈추면 어떻게 알아들었는지 물어본다.
    private func read() async {
        guard !form.text.isEmpty, !byHand || form.when != nil else { return (draft, problem) = (nil, nil) }
        try? await Task.sleep(for: .milliseconds(350))
        guard !Task.isCancelled else { return }
        do throws(Fault) {
            let new = try await plop.auto.preview(form)
            if !Task.isCancelled { (draft, problem) = (new, nil) }
        } catch {
            guard !Task.isCancelled else { return }
            draft = nil
            problem = switch error {
            // 때가 없다는 말에는 다른 앱에 하는 말(칸 이름)이 섞여 있다
            case .refused(400, _) where !byHand: say("언제 할지 찾지 못했어요. “내일 아침 8시에”처럼 때를 함께 적거나 아래에서 직접 골라 주세요")
            case .refused(_, let words): words
            default: nil
            }
        }
    }

    private func make() {
        isMaking = true
        Task {
            if let new = await plop.add(booking: form) { go(.booking(new.id)) }
            isMaking = false
        }
    }
}

/// 무엇을 할지 적는 칸.
struct BookingWords: View {
    @Binding var text: String
    @Binding var isTyping: Bool
    let hint: String
    /// 비어 있을 때의 높이. 그보다 길게 적으면 따라 자란다.
    var least: CGFloat = 0
    /// 아이폰에서 기능을 부탁하는 칸은 카드처럼 둥글고 옅은 선을 두른다.
    var isCard = false

    var body: some View {
        if isCard, !isMac {
            plate(RoundedRectangle(cornerRadius: 18, style: .continuous), Tone.line, 1)
        } else {
            plate(Bubble(), Tone.edge, pick(1, 0.67))
        }
    }

    private func plate(_ shape: some InsettableShape, _ tone: Color, _ width: CGFloat) -> some View {
        Editor($text, hint, lines: 2...8, size: pick(nil, 16), gap: 4, focus: $isTyping)
            .frame(minHeight: least, alignment: .top)
            .padding(.horizontal, Space.card)
            .padding(.vertical, pick(Space.medium, 14))
            // 글보다 큰 칸의 빈 곳을 눌러도 글자판이 올라온다
            .contentShape(Rectangle())
            .onTapGesture { isTyping = true }
            .background(Tone.card, in: shape)
            .overlay { shape.strokeBorder(tone, lineWidth: width).opacity(isMac && isTyping ? 0 : 1).allowsHitTesting(false) }
            .focusRing(isTyping, shape)
    }
}

/// plop 이 어떻게 알아들었는지.
private struct BookingRead: View {
    let draft: BookingDraft

    var body: some View {
        Card {
            VStack(alignment: .leading, spacing: Space.small) {
                if let when = draft.when { Text(when).type(.head).foregroundStyle(Tone.strong) }
                if let what = draft.what { Text(what).type(.row).foregroundStyle(Tone.text) }
                ForEach([draft.until, draft.tell, draft.asks].compactMap(\.self), id: \.self) { Text($0).type(.sub).foregroundStyle(Tone.faint) }
            }
        }
    }
}

/// 이런 것도 시킬 수 있다는 보기. 누르면 그대로 적힌다.
private struct BookingIdeaList: View {
    let ideas: [BookingIdeas]
    let pick: (String) -> Void

    var body: some View {
        ForEach(ideas) { group in
            VStack(alignment: .leading, spacing: Space.small) {
                SectionHead(group.id).padding(.horizontal, Space.row)
                Rows { ForEach(group.items) { item in LongRow(item.title, item.text, action: { pick(item.text) }) { EmptyView() } } }
            }
        }
    }
}
