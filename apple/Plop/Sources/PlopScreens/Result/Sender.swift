import PlopData
import PlopStore
import SwiftUI

/// 결과물을 다른 앱으로 보내고, 저장하고, 복사하는 손. 두 기기의 시스템 창을 여기서만 부른다.
enum Sender {
    /// 파일을 받아 온 뒤 시스템의 보내기 창을 연다.
    static func send(_ show: Show, _ plop: Plop) async {
        if let web = show.web, show.media == nil { return offer(web) }
        if let file = await plop.file(of: show) { offer(file) }
    }

    #if os(macOS)
    static func copy(_ text: String) {
        NSPasteboard.general.clearContents()
        NSPasteboard.general.setString(text, forType: .string)
    }

    private static func offer(_ url: URL) {
        guard let window = NSApp.keyWindow, let view = window.contentView else { return }
        let spot = view.convert(window.mouseLocationOutsideOfEventStream, from: nil)
        NSSharingServicePicker(items: [url]).show(relativeTo: CGRect(origin: spot, size: CGSize(width: 1, height: 1)), of: view, preferredEdge: .minY)
    }

    /// 어디에 둘지 고르게 하고 저장한다.
    static func save(_ show: Show, _ plop: Plop) async {
        guard let file = await plop.file(of: show) else { return }
        let panel = NSSavePanel()
        panel.nameFieldStringValue = file.lastPathComponent
        guard panel.runModal() == .OK, let place = panel.url else { return }
        do {
            if FileManager.default.fileExists(atPath: place.path) {
                _ = try FileManager.default.replaceItemAt(place, withItemAt: file)
            } else {
                try FileManager.default.moveItem(at: file, to: place)
            }
            plop.mention(say("저장했어요"))
        } catch {
            plop.mention(say("저장하지 못했어요"))
        }
    }
    #else
    static func copy(_ text: String) { UIPasteboard.general.string = text }

    private static func offer(_ url: URL) {
        let scene = UIApplication.shared.connectedScenes.compactMap { $0 as? UIWindowScene }.first { $0.activationState == .foregroundActive }
        guard var top = scene?.keyWindow?.rootViewController else { return }
        while let next = top.presentedViewController { top = next }
        let sheet = UIActivityViewController(activityItems: [url], applicationActivities: nil)
        // 넓은 화면에서는 누른 자리가 있어야 뜬다
        sheet.popoverPresentationController?.sourceView = top.view
        sheet.popoverPresentationController?.sourceRect = CGRect(x: top.view.bounds.maxX - 40, y: 60, width: 1, height: 1)
        top.present(sheet, animated: true)
    }

    /// 아이폰은 시스템의 보내기 창에 "파일에 저장"과 "이미지 저장"이 함께 있다.
    static func save(_ show: Show, _ plop: Plop) async { await send(show, plop) }
    #endif
}
