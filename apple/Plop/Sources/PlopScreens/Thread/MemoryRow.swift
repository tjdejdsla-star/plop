import PlopData
import PlopDesign
import PlopStore
import SwiftUI

/// 답 끝의 "기억해 둘게요" 한 줄. 적은 것은 잊게 하고, 물어본 것은 여기서 답한다.
struct MemoryRow: View {
    let note: MemoryNote
    let plop: Plop
    /// 여기서 방금 한 것.
    @State private var did: Deed?
    @Environment(\.go) private var go
    @Environment(\.thud) private var thud
    @Environment(\.dynamicTypeSize) private var size

    private enum Deed { case kept, dropped, forgot }

    var body: some View {
        Group {
            if let project = note.project {
                Button { go(.memory(project)) } label: { projectLine(project) }
                    .buttonStyle(.plain)
                    .accessibilityHint(say("프로젝트 기억 열기"))
            } else {
                mine
            }
        }
        .padding(.vertical, 4)
        .onAppear { plop.settings.me.know() }
    }

    private func projectLine(_ project: String) -> some View {
        HStack(alignment: .firstTextBaseline, spacing: 8) {
            Glyph(.keep, 12, .medium).foregroundStyle(Tone.faint)
            words(say("\(project) 기억에 적어 둘게요"), Tone.strong)
            Spacer(minLength: 0)
            Glyph(.next, 12, .semibold).foregroundStyle(Tone.trace)
        }
        .contentShape(Rectangle())
    }

    private var mine: some View {
        let isGone = did == .dropped || did == .forgot
        return VStack(alignment: .leading, spacing: 12) {
            HStack(alignment: .firstTextBaseline, spacing: 8) {
                Glyph(isGone ? .unkeep : .keep, 12, .medium).foregroundStyle(Tone.faint)
                words(head, isGone ? Tone.faint : Tone.strong).strikethrough(isGone, color: Tone.faint)
                Spacer(minLength: 0)
                if did == nil, !note.isAsking, let fact { drop(fact) }
            }
            if did == nil, note.isAsking, let asked {
                HStack(spacing: 8) {
                    GlassButton(say("아니요")) { settle(asked, keep: false) }
                    GlassButton(say("기억하기"), nil, .main) { settle(asked, keep: true) }
                }
            }
        }
        .animation(.easeOut(duration: 0.24), value: did)
    }

    private func drop(_ fact: AboutMe.Fact) -> some View {
        Button {
            thud()
            did = .forgot
            plop.forget(fact: fact)
        } label: {
            Text(say("잊기")).type(.sub, .semibold).foregroundStyle(Tone.strong).padding(.vertical, 10).padding(.horizontal, 8).contentShape(Rectangle())
        }
        .buttonStyle(.plain)
        .padding(.vertical, -10)
        .padding(.trailing, -8)
        .accessibilityHint(say("7일 안에는 설정에서 되살릴 수 있어요"))
    }

    private func words(_ head: String, _ tone: Color) -> some View {
        let factor = TypeStep.sub.factor(size)
        let lead = Text(verbatim: head + "  ").font(TypeStep.sub.font(factor, .medium)).foregroundStyle(Tone.faint)
        let rest = Text(verbatim: note.text).font(TypeStep.value.font(factor, .medium)).foregroundStyle(tone)
        return Text("\(lead)\(rest)").multilineTextAlignment(.leading).fixedSize(horizontal: false, vertical: true)
    }

    private func settle(_ asked: AboutMe.Fact, keep: Bool) {
        did = keep ? .kept : .dropped
        plop.settle(maybe: asked, keep: keep)
    }

    private var fact: AboutMe.Fact? { plop.settings.me.value?.facts.first { $0.text == note.text } }
    private var asked: AboutMe.Fact? { plop.settings.me.value?.maybe.first { $0.text == note.text } }

    private var head: String {
        switch did {
        case .kept: say("기억했어요")
        case .dropped: say("적지 않았어요")
        case .forgot: say("잊었어요")
        case nil where !note.isAsking: say("기억해 둘게요")
        case nil: asked == nil && fact != nil ? say("기억했어요") : say("기억해 둘까요?")
        }
    }
}

/// 답의 글과 그 끝의 기억 줄. 떼어 보이지 않는 자리에서는 글 그대로다.
struct WithMemory<Words: View>: View {
    let said: Item.Said
    let plop: Plop
    @ViewBuilder let words: (Item.Said) -> Words
    @Environment(\.tellsMemory) private var isOn

    var body: some View {
        let (text, notes) = isOn ? MemoryNote.split(said.text) : (said.text, [])
        if notes.isEmpty {
            words(said)
        } else {
            VStack(alignment: .leading, spacing: 7) {
                if !text.isEmpty { words(bare(text)) }
                ForEach(notes, id: \.self) { MemoryRow(note: $0, plop: plop) }
            }
        }
    }

    private func bare(_ text: String) -> Item.Said {
        var said = said
        said.text = text
        return said
    }
}
