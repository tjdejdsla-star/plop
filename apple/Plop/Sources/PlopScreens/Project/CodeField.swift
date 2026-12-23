import CoreTransferable
import PlopData
import PlopDesign
import PlopStore
import SwiftUI
import UniformTypeIdentifiers

/// 파일을 고치는 칸. 시스템이 따옴표를 굽거나 줄표를 잇는 것을 끈다. 코드가 그러면 깨진다.
struct CodeField {
    @Binding var text: String
    @Environment(\.dynamicTypeSize) private var textSize

    fileprivate static let inset: CGFloat = 20
    fileprivate var size: CGFloat { TypeStep.sub.size * TypeStep.sub.factor(textSize) }

    final class Keeper: NSObject {
        var text: Binding<String>
        init(_ text: Binding<String>) { self.text = text }
    }

    func makeCoordinator() -> Keeper { Keeper($text) }
}

#if os(macOS)
import AppKit

extension CodeField.Keeper: NSTextViewDelegate {
    func textDidChange(_ note: Notification) {
        if let view = note.object as? NSTextView { text.wrappedValue = view.string }
    }
}

extension CodeField: NSViewRepresentable {
    func makeNSView(context: Context) -> NSScrollView {
        let scroll = NSTextView.scrollableTextView()
        scroll.drawsBackground = false
        guard let view = scroll.documentView as? NSTextView else { return scroll }
        view.delegate = context.coordinator
        view.isRichText = false
        view.allowsUndo = true
        view.usesFindBar = true
        view.drawsBackground = false
        view.isAutomaticQuoteSubstitutionEnabled = false
        view.isAutomaticDashSubstitutionEnabled = false
        view.isAutomaticTextReplacementEnabled = false
        view.isAutomaticSpellingCorrectionEnabled = false
        view.isAutomaticLinkDetectionEnabled = false
        view.textContainerInset = NSSize(width: Self.inset, height: Self.inset)
        view.string = text
        view.font = .monospacedSystemFont(ofSize: size, weight: .regular)
        view.textColor = .labelColor
        DispatchQueue.main.async { view.window?.makeFirstResponder(view) }
        return scroll
    }

    func updateNSView(_ scroll: NSScrollView, context: Context) {
        context.coordinator.text = $text
        guard let view = scroll.documentView as? NSTextView else { return }
        // 내가 친 것이 되돌아온 것이면 건드리지 않는다. 다시 넣으면 커서가 끝으로 튄다
        if view.string != text { view.string = text }
        if view.font?.pointSize != size { view.font = .monospacedSystemFont(ofSize: size, weight: .regular) }
    }
}
#else
import UIKit

extension CodeField.Keeper: UITextViewDelegate {
    func textViewDidChange(_ view: UITextView) { text.wrappedValue = view.text }
}

extension CodeField: UIViewRepresentable {
    func makeUIView(context: Context) -> UITextView {
        let view = UITextView()
        view.delegate = context.coordinator
        view.backgroundColor = .clear
        view.smartQuotesType = .no
        view.smartDashesType = .no
        view.smartInsertDeleteType = .no
        view.autocorrectionType = .no
        view.autocapitalizationType = .none
        view.spellCheckingType = .no
        view.isFindInteractionEnabled = true
        view.keyboardDismissMode = .interactive
        view.textContainerInset = UIEdgeInsets(top: Self.inset, left: Self.inset - 5, bottom: Self.inset, right: Self.inset - 5)
        view.text = text
        view.font = .monospacedSystemFont(ofSize: size, weight: .regular)
        view.textColor = .label
        return view
    }

    func updateUIView(_ view: UITextView, context: Context) {
        context.coordinator.text = $text
        if view.text != text { view.text = text }
        if view.font?.pointSize != size { view.font = .monospacedSystemFont(ofSize: size, weight: .regular) }
    }
}
#endif

/// 다른 앱에 건넬 파일 하나. 받을 앱을 고른 뒤에야 가져온다.
nonisolated struct Parcel: Transferable {
    let media: Media
    let name: String
    let loader: Loader

    static var transferRepresentation: some TransferRepresentation {
        FileRepresentation(exportedContentType: .data) { parcel in
            SentTransferredFile(try await parcel.loader.file(parcel.media, named: parcel.name))
        }
        .suggestedFileName { $0.name }
    }
}

/// 위 막대의 보내기 단추.
struct SendButton: View {
    let parcel: Parcel

    var body: some View {
        ShareLink(item: parcel, preview: SharePreview(parcel.name)) {
            #if os(macOS)
            Glyph(.share, 15, .medium).foregroundStyle(Tone.muted).frame(width: 32, height: 32).glass(Circle(), interactive: true)
            #else
            Glyph(.share, 17, .medium)
            #endif
        }
        .buttonStyle(.plain)
        .accessibilityLabel(say("다른 앱으로 보내기"))
    }
}
