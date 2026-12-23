#if os(iOS)
import AVFoundation
import PlopDesign
import SwiftUI
import VisionKit

/// 카메라로 QR 을 찾는다. 허용은 이 장면이 열릴 때 처음 묻는다.
struct PairScan: View {
    private enum Eye { case waiting, open, denied, none }

    let pairer: Pairer
    @State private var eye = Eye.waiting
    @Environment(\.openURL) private var open
    @Environment(\.scenePhase) private var phase

    var body: some View {
        StartScene(title, sub: sub) {
            if eye == .open || eye == .waiting { finder } else { StartMark(.camera) }
        } acts: {
            if eye == .denied {
                GlassButton(say("설정 열기"), .settings, .main, size: .big, wide: true) {
                    URL(string: UIApplication.openSettingsURLString).map { open($0) }
                }
            }
            Halves {
                PairPhoto(pairer: pairer)
                if eye == .none || eye == .denied { PairPaste(pairer: pairer) }
            }
            GlassButton(say("그만두기"), size: .big, wide: true) { pairer.rest() }
        }
        .task(id: phase) { if phase == .active { await look() } }
    }

    private var finder: some View {
        ZStack {
            Tone.fill
            if eye == .open { Finder { pairer.read($0) } }
        }
        .aspectRatio(1, contentMode: .fit)
        .frame(maxWidth: 320)
        .clipShape(RoundedRectangle(cornerRadius: Round.large))
        .overlay { RoundedRectangle(cornerRadius: Round.large).strokeBorder(Tone.edge, lineWidth: 1) }
        .accessibilityLabel(say("카메라"))
    }

    private var title: String {
        switch eye {
        case .waiting, .open: say("QR 을 네모 안에 담아 주세요")
        case .denied: say("카메라를 쓸 수 없어요")
        case .none: say("이 기기에서는 QR 을 찍을 수 없어요")
        }
    }

    private var sub: String? {
        switch eye {
        case .waiting, .open: nil
        case .denied: say("설정에서 카메라를 켜거나, QR 을 찍어 둔 사진을 골라 주세요")
        case .none: say("QR 을 찍어 둔 사진을 고르거나 주소를 붙여 넣어 주세요")
        }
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
