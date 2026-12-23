#if os(iOS)
import PlopData
import PlopDesign
import PlopStore
import SwiftUI

/// 공유 창. 무엇을 보내는지 보여 주고, 한 줄 붙여 맡기거나 메모로 담는다.
public struct ShareSheet: View {
    @State private var sharing: Sharing
    @FocusState private var isWriting: Bool
    @Environment(\.dynamicTypeSize) private var textSize

    public init(_ sharing: Sharing) { _sharing = State(initialValue: sharing) }

    public var body: some View {
        VStack(spacing: 0) {
            bar
            ScrollView {
                VStack(alignment: .leading, spacing: Space.large) {
                    if sharing.isAlone {
                        note(say("먼저 plop 앱에서 컴퓨터를 이어 주세요"))
                    } else {
                        Chooser($sharing.kind, [Choice(.line, say("맡기기"), .work), Choice(.memo, say("메모"), .memo)], wide: true)
                    }
                    if let trouble = sharing.trouble { note(trouble) }
                    field
                    given
                }
                .padding(Space.side)
            }
            .scrollBounceBehavior(.basedOnSize)
        }
        .background(Tone.page)
        .overlay { if case .over(let words) = sharing.stage { over(words) } }
        .animation(Move.small, value: sharing.stage)
        .disabled(sharing.stage == .sending)
    }

    // MARK: 위의 줄

    private var bar: some View {
        HStack {
            Button(say("취소")) { sharing.cancel() }.type(.row).foregroundStyle(Tone.muted).frame(minHeight: Extent.touch)
            Spacer()
            Glyph(.plop, 22).foregroundStyle(Tone.strong)
            Spacer()
            Button { Task { await sharing.send() } } label: {
                Group {
                    if sharing.stage == .sending { ProgressView().controlSize(.small) } else { Text(sharing.kind == .memo ? say("담기") : say("보내기")).type(.row, .semibold) }
                }
                .foregroundStyle(sharing.canSend ? Tone.strong : Tone.trace)
                .frame(minWidth: 44, minHeight: Extent.touch, alignment: .trailing)
            }
            .disabled(!sharing.canSend)
        }
        .buttonStyle(.plain)
        .padding(.horizontal, Space.side)
        .padding(.top, Space.small)
    }

    private var field: some View {
        TextField("", text: $sharing.note, prompt: Text(hint).foregroundStyle(Tone.trace), axis: .vertical)
            .type(.body)
            .foregroundStyle(Tone.strong)
            .lineLimit(3...8)
            .focused($isWriting)
            .padding(Space.card)
            .background(Tone.card, in: .bubble)
            .overlay { Bubble().strokeBorder(Tone.edge, lineWidth: 0.5) }
            .onAppear { isWriting = !sharing.isAlone }
            .accessibilityLabel(hint)
    }

    private var hint: String {
        if sharing.kind == .memo { return say("왜 담는지 한 줄 적어 두면 좋아요") }
        return sharing.files.isEmpty && sharing.links.isEmpty ? say("한 줄 덧붙이기") : say("이걸로 무엇을 할까요?")
    }

    // MARK: 받은 것

    @ViewBuilder private var given: some View {
        if sharing.stage == .taking { SkeletonRows(1) }
        if !sharing.given.isEmpty {
            Text(sharing.given).type(.sub).foregroundStyle(Tone.text).lineLimit(8)
                .padding(Space.card).frame(maxWidth: .infinity, alignment: .leading).background(Tone.fill, in: .bubble)
        }
        ForEach(sharing.links, id: \.self) { link in
            row(.link, link.host() ?? link.absoluteString, link.path().count > 1 ? link.path() : nil)
        }
        if !sharing.files.isEmpty { files }
    }

    private var files: some View {
        VStack(alignment: .leading, spacing: Space.small) {
            ForEach(sharing.files, id: \.url) { file in
                HStack(spacing: Space.medium) {
                    if let thumb = sharing.thumbs[file.url] {
                        Image(uiImage: thumb).resizable().scaledToFill().frame(width: 56, height: 56).clipShape(.rect(cornerRadius: Round.small, style: .continuous)).accessibilityHidden(true)
                    }
                    row(file.type.hasPrefix("video/") ? .wave : file.type.hasPrefix("image/") ? .photo : .file, file.name, weight(file.url), hasIcon: sharing.thumbs[file.url] == nil)
                    Button { sharing.drop(file) } label: {
                        Glyph(.close, 13).foregroundStyle(Tone.muted).frame(width: Extent.touch, height: Extent.touch).contentShape(.rect)
                    }
                    .buttonStyle(.plain)
                    .accessibilityLabel(say("빼기"))
                }
            }
        }
    }

    private func weight(_ url: URL) -> String? {
        (try? url.resourceValues(forKeys: [.fileSizeKey]).fileSize).map { Int64($0).formatted(.byteCount(style: .file)) }
    }

    private func row(_ icon: Icon, _ title: String, _ sub: String?, hasIcon: Bool = true) -> some View {
        HStack(spacing: Space.medium) {
            if hasIcon { Glyph(icon).foregroundStyle(Tone.muted).frame(width: 40, height: 40).background(Tone.fill, in: .rect(cornerRadius: Round.small, style: .continuous)) }
            VStack(alignment: .leading, spacing: 2) {
                Text(title).type(.row).foregroundStyle(Tone.strong).lineLimit(textSize.isAccessibilitySize ? 2 : 1).truncationMode(.middle)
                if let sub { Text(sub).type(.sub).foregroundStyle(Tone.faint).lineLimit(1).truncationMode(.middle) }
            }
            Spacer(minLength: 0)
        }
        .accessibilityElement(children: .combine)
    }

    private func note(_ words: String) -> some View {
        HStack(alignment: .firstTextBaseline, spacing: Space.small) {
            Glyph(.info, 15).foregroundStyle(Tone.muted)
            Text(words).type(.sub).foregroundStyle(Tone.text)
        }
        .accessibilityElement(children: .combine)
    }

    private func over(_ words: String) -> some View {
        VStack(spacing: Space.medium) {
            Glyph(.check, 26, .semibold).foregroundStyle(Tone.strong)
            Text(words).type(.head).foregroundStyle(Tone.strong).multilineTextAlignment(.center)
        }
        .padding(Space.wide)
        .frame(maxWidth: .infinity, maxHeight: .infinity)
        .background(Tone.page)
        .transition(.opacity)
        .onAppear { AccessibilityNotification.Announcement(words).post() }
    }
}
#endif
