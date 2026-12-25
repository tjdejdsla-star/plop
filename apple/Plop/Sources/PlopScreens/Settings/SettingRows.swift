import PlopData
import PlopDesign
import PlopStore
import SwiftUI

/// 설명이 여러 줄인 줄. `Row` 의 둘째 줄은 한 줄에서 잘린다.
struct LongRow<Tail: View>: View {
    private let title: String
    private let about: String?
    private let action: (() -> Void)?
    private let tail: Tail

    /// 누르는 줄.
    init(_ title: String, _ about: String?, action: (() -> Void)?, @ViewBuilder tail: () -> Tail) {
        self.title = title
        self.about = about
        self.action = action
        self.tail = tail()
    }

    /// 보기만 하는 줄. 누를 것은 오른쪽에 둔다.
    init(_ title: String, _ about: String?, @ViewBuilder tail: () -> Tail) { self.init(title, about, action: nil, tail: tail) }

    var body: some View {
        if let action { Button(action: action) { face }.buttonStyle(LongRowStyle()) } else { face }
    }

    private var face: some View {
        HStack(spacing: pick(14, Space.medium)) {
            VStack(alignment: .leading, spacing: pick(3, 4)) {
                Text(title).type(.row, pick(.medium, .regular)).foregroundStyle(Tone.text)
                if let about { Text(about).type(.sub).foregroundStyle(pick(Tone.faint, Tone.muted)) }
            }
            .multilineTextAlignment(.leading)
            .fixedSize(horizontal: false, vertical: true)
            .frame(maxWidth: .infinity, alignment: .leading)
            tail
        }
        .padding(.horizontal, Space.row)
        .padding(.vertical, 8)
        .frame(minHeight: about == nil ? pick(41, 44) : pick(56, 60))
        .contentShape(Rectangle())
    }
}

private struct LongRowStyle: ButtonStyle {
    @State private var isOver = false

    func makeBody(configuration: Configuration) -> some View {
        configuration.label
            .background { Tone.hover.opacity(configuration.isPressed || isOver ? 1 : 0).padding(.horizontal, pick(0, -Space.side)) }
            .onHover { isOver = $0 }
    }
}

/// 여럿 가운데 하나를 고르는 줄. 고른 줄에 체크가 붙는다.
struct PickRow: View {
    private let title: String
    private let about: String?
    private let isPicked: Bool
    private let choose: () -> Void

    init(_ title: String, _ about: String? = nil, isPicked: Bool, pick: @escaping () -> Void) {
        self.title = title
        self.about = about
        self.isPicked = isPicked
        choose = pick
    }

    var body: some View {
        LongRow(title, about, action: choose) {
            Glyph(.check, pick(12, 16), .semibold).foregroundStyle(Tone.strong).opacity(isPicked ? 1 : 0)
        }
        .feel(isPicked)
        .accessibilityAddTraits(isPicked ? .isSelected : [])
    }
}

/// 설정에서 가져와 보이는 묶음들. 아직이면 줄의 뼈대를, 못 가져왔으면 그 까닭과 다시 하기를 그 자리에 둔다.
struct SettingLoaded<Value: Sendable & Equatable, Content: View>: View {
    private let shelf: Shelf<Value>
    private let failed: String?
    private let content: (Value) -> Content

    /// `failed` 는 무엇을 못 가져왔는지. 없으면 까닭만 적는다.
    init(_ shelf: Shelf<Value>, failed: String? = nil, @ViewBuilder content: @escaping (Value) -> Content) {
        self.shelf = shelf
        self.failed = failed
        self.content = content
    }

    var body: some View {
        Group {
            if let value = shelf.value {
                VStack(alignment: .leading, spacing: SettingGap.between) { content(value) }
            } else if let fault = shelf.fault {
                MissedRow(words: failed ?? fault.line, isBusy: shelf.isLoading) { shelf.refresh() }
            } else {
                Rows { SkeletonRows(4) }.padding(.top, SettingGap.plain)
            }
        }
        .task(id: ObjectIdentifier(shelf)) { await shelf.watch() }
    }
}

/// 가져오지 못한 묶음의 자리. 한 줄과 다시 시도.
struct MissedRow: View {
    let words: String
    let isBusy: Bool
    let retry: () -> Void

    var body: some View {
        #if os(macOS)
        Rows {
            HStack(spacing: 8) {
                Text(words).type(.sub).foregroundStyle(Tone.muted).frame(maxWidth: .infinity, alignment: .leading)
                GlassButton(isBusy ? say("확인 중…") : say("다시 시도"), size: .small, action: retry).disabled(isBusy)
            }
            .padding(.horizontal, Space.row)
            .frame(minHeight: 41)
        }
        #else
        ViewThatFits(in: .horizontal) {
            HStack(spacing: 12) {
                Text(words).fixedSize()
                Spacer(minLength: 0)
                button
            }
            VStack(alignment: .leading, spacing: 8) {
                Text(words).fixedSize(horizontal: false, vertical: true)
                button
            }
            .frame(maxWidth: .infinity, alignment: .leading)
        }
        .type(.value)
        .foregroundStyle(Tone.muted)
        .padding(.horizontal, 16)
        .padding(.vertical, 6)
        .background(Tone.card, in: .rect(cornerRadius: 18))
        .padding(.top, 16)
        #endif
    }

    #if os(iOS)
    private var button: some View { WordButton(isBusy ? say("확인 중…") : say("다시 시도"), .retry, step: .value, tone: Tone.strong, action: retry).disabled(isBusy) }
    #endif
}

/// 묶음 안의 빈 자리. Mac 에서 비어 있다고 알리는 한 줄.
struct EmptyLine: View {
    let words: String

    init(_ words: String) { self.words = words }

    var body: some View {
        Text(words).type(.sub).foregroundStyle(Tone.faint)
            .padding(.horizontal, Space.row)
            .frame(maxWidth: .infinity, minHeight: pick(41, 44), alignment: .leading)
    }
}

/// 카드 안에서 한 줄을 적어 더하는 자리. 칸이 비면 단추가 눌리지 않는다.
struct AddLine: View {
    private let hint: String
    private let yes: String
    private let add: (String) async -> Bool
    @State private var text = ""
    @State private var isBusy = false

    init(_ hint: String, add: @escaping (String) -> Void) {
        self.init(hint) { words in
            add(words)
            return true
        }
    }

    /// 더하지 못했으면 거짓을 준다. 그러면 적은 글을 그대로 둔다.
    init(_ hint: String, yes: String? = nil, trying add: @escaping (String) async -> Bool) {
        self.hint = hint
        self.yes = yes ?? say("더하기")
        self.add = add
    }

    var body: some View {
        HStack(spacing: Space.small) {
            Field($text, hint, done: send)
            GlassButton(yes, size: .small, action: send).disabled(said.isEmpty || isBusy)
        }
        .padding(.horizontal, Space.row)
        .padding(.vertical, Space.medium)
    }

    private var said: String { text.trimmingCharacters(in: .whitespacesAndNewlines) }

    private func send() {
        guard !said.isEmpty, !isBusy else { return }
        let words = said
        isBusy = true
        Task {
            if await add(words) { text = "" }
            isBusy = false
        }
    }
}
