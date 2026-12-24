#if os(iOS)
import AVFoundation
import PlopDesign
import SwiftUI
import VisionKit

/// 카메라로 QR 을 찾는 장. 허용은 이 장이 열릴 때 처음 묻는다.
struct PairScan: View {
    private enum Eye { case waiting, open, denied, none }

    let pairer: Pairer
    /// 사진에서 고르기로 바꾼다.
    let pick: () -> Void
    @State private var eye = Eye.waiting
    @Environment(\.openURL) private var open
    @Environment(\.scenePhase) private var phase

    var body: some View {
        StartSheet(say("QR 코드 스캔")) {
            VStack(spacing: 18) {
                if eye == .open || eye == .waiting {
                    ZStack {
                        Tone.fill
                        if eye == .open { Finder { pairer.read($0) } }
                    }
                    .clipShape(RoundedRectangle(cornerRadius: 24, style: .continuous))
                    .accessibilityLabel(say("카메라"))
                    Text(say("Mac에 표시된 QR 코드를 비춰 주세요.")).type(.row)
                } else {
                    Spacer()
                    Glyph(.camera, 34)
                    Text(say("카메라를 사용할 수 없어요")).type(.title)
                    if eye == .denied {
                        StartWord(title: say("설정에서 카메라 허용"), tone: Tone.strong) { URL(string: UIApplication.openSettingsURLString).map { open($0) } }
                    }
                    Spacer()
                }
                StartButton(say("사진에서 QR 코드 선택"), .photo, action: pick)
            }
            .multilineTextAlignment(.center)
        }
        .task(id: phase) { if phase == .active { await look() } }
    }

    private func look() async {
        guard DataScannerViewController.isSupported else { return eye = .none }
        eye = await AVCaptureDevice.requestAccess(for: .video) ? .open : .denied
    }
}

/// QR 만 찾는 시스템의 카메라 화면.
private struct Finder: UIViewControllerRepresentable {
    let found: (String) -> Void

    func makeUIViewController(context: Context) -> DataScannerViewController {
        let view = DataScannerViewController(recognizedDataTypes: [.barcode(symbologies: [.qr])], isHighlightingEnabled: true)
        view.delegate = context.coordinator
        return view
    }

    func updateUIViewController(_ view: DataScannerViewController, context: Context) { try? view.startScanning() }

    static func dismantleUIViewController(_ view: DataScannerViewController, coordinator: Watcher) { view.stopScanning() }

    func makeCoordinator() -> Watcher { Watcher(found) }

    final class Watcher: NSObject, DataScannerViewControllerDelegate {
        private let found: (String) -> Void
        private var isDone = false

        init(_ found: @escaping (String) -> Void) { self.found = found }

        func dataScanner(_ scanner: DataScannerViewController, didAdd items: [RecognizedItem], allItems: [RecognizedItem]) {
            guard !isDone else { return }
            for case .barcode(let code) in items {
                guard let text = code.payloadStringValue else { continue }
                isDone = true
                UINotificationFeedbackGenerator().notificationOccurred(.success)
                return found(text)
            }
        }
    }
}
#endif
