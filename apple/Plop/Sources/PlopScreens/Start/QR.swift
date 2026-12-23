import CoreImage
import CoreImage.CIFilterBuiltins

/// QR 을 그리고 읽는다.
nonisolated enum QR {
    static func draw(_ text: String) -> CGImage? {
        let filter = CIFilter.qrCodeGenerator()
        filter.message = Data(text.utf8)
        filter.correctionLevel = "M"
        // 한 칸이 화면의 여러 점이 되게 키워 둔다. 그대로 늘리면 흐려져 읽히지 않는다
        guard let image = filter.outputImage?.transformed(by: CGAffineTransform(scaleX: 10, y: 10)) else { return nil }
        return CIContext().createCGImage(image, from: image.extent)
    }

    /// 사진 한 장에 QR 이 여럿이면 plop 의 것부터.
    static func read(_ data: Data) -> String? {
        guard let image = CIImage(data: data, options: [.applyOrientationProperty: true]) else { return nil }
        let detector = CIDetector(ofType: CIDetectorTypeQRCode, context: nil, options: [CIDetectorAccuracy: CIDetectorAccuracyHigh])
        let found = (detector?.features(in: image) ?? []).compactMap { ($0 as? CIQRCodeFeature)?.messageString }
        return found.first { $0.lowercased().hasPrefix("plop:") } ?? found.first
    }
}
