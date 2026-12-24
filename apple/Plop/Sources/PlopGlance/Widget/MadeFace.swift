#if os(iOS)
import PlopData
import PlopDesign
import SwiftUI
import UIKit
import WidgetKit

/// "결과" 위젯. 그림이 있는 새 결과는 그림을 앞세우고, 없으면 줄로 보인다.
struct MadeFace: View {
    enum Size { case medium, large }
    let kept: Kept
    let size: Size
    var pictures = Pictures()
    @Environment(\.widgetRenderingMode) private var mode

    private var makes: [Glance.Made] { kept.glance.makes }
    private var ink: Ink { Ink(mode) }

    var body: some View {
        VStack(alignment: .leading, spacing: 0) {
            Heading(title: say("결과"), isStale: kept.isStale)
            if let problem = kept.problem {
                Quiet(problem)
            } else if let first = makes.first {
                full(first)
                Spacer(minLength: 0)
            } else {
                Quiet(say("아직 결과가 없어요"))
            }
        }
        .frame(maxWidth: .infinity, maxHeight: .infinity, alignment: .topLeading)
    }

    @ViewBuilder private func full(_ first: Glance.Made) -> some View {
        let image = image(first)
        switch (size, image) {
        case (.medium, let image?):
            open(first) { side(first, image) }.padding(.top, 9)
        case (.medium, nil):
            rows(makes.prefix(2)).padding(.top, 12)
        case (.large, let image?):
            open(first) { banner(first, image) }.padding(.top, 9)
            rows(makes.dropFirst().prefix(2)).padding(.top, 14)
        case (.large, nil):
            open(first) { words(first) }.padding(.top, 9)
            rows(makes.dropFirst().prefix(3)).padding(.top, 14)
        }
    }

    // MARK: 맨 앞의 결과

    private func side(_ made: Glance.Made, _ image: UIImage) -> some View {
        HStack(alignment: .top, spacing: 12) {
            Thumb(image: image, made: made, corner: Face.corner(96)).frame(width: 96, height: 96)
            VStack(alignment: .leading, spacing: 0) {
                name(made, lines: 2).lineSpacing(1).fixedSize(horizontal: false, vertical: true)
                if let detail = made.detail {
                    Text(detail.bound).font(.system(size: 12)).lineSpacing(1.5).foregroundStyle(ink.faint).lineLimit(3).padding(.top, 4)
                }
            }
            .frame(maxWidth: .infinity, maxHeight: 96, alignment: .topLeading)
        }
    }

    private func banner(_ made: Glance.Made, _ image: UIImage) -> some View {
        VStack(alignment: .leading, spacing: 0) {
            Thumb(image: image, made: made, corner: 24).frame(maxWidth: .infinity, minHeight: 110, maxHeight: 180)
            name(made, lines: 1).padding(.top, 10)
            if let detail = made.detail {
                Text(detail.bound).font(.system(size: 12)).foregroundStyle(ink.faint).lineLimit(1).padding(.top, 2)
            }
        }
    }

    private func words(_ made: Glance.Made) -> some View {
        VStack(alignment: .leading, spacing: 0) {
            HStack(spacing: 10) {
                Face(made: made, side: 30)
                name(made, lines: 2)
            }
            if let detail = made.detail {
                Text(detail.bound).font(.system(size: 12)).lineSpacing(2).foregroundStyle(ink.muted).lineLimit(3).padding(.top, 10)
            }
        }
        .padding(14)
        .frame(maxWidth: .infinity, alignment: .leading)
        .background(ink.fill.opacity(0.7), in: .rect(cornerRadius: 24, style: .circular))
    }

    private func name(_ made: Glance.Made, lines: Int) -> some View {
        Text(made.title.bound).font(.system(size: 15, weight: .semibold)).tracking(-0.3).foregroundStyle(ink.strong).lineLimit(lines)
    }

    // MARK: 줄

    private func rows(_ makes: ArraySlice<Glance.Made>) -> some View {
        VStack(spacing: 12) { ForEach(makes) { made in open(made) { row(made) } } }
    }

    private func row(_ made: Glance.Made) -> some View {
        HStack(spacing: 9) {
            if let image = image(made) {
                Thumb(image: image, made: made, corner: Face.corner(28)).frame(width: 28, height: 28)
            } else {
                Face(made: made, side: 28)
            }
            VStack(alignment: .leading, spacing: 1) {
                Text(made.title).font(.system(size: 13, weight: .medium)).tracking(-0.2).foregroundStyle(ink.strong).lineLimit(1)
                if let detail = made.detail { Text(detail).font(.system(size: 11.5)).foregroundStyle(ink.faint).lineLimit(1) }
            }
            Spacer(minLength: 0)
        }
    }

    @ViewBuilder private func open(_ made: Glance.Made, @ViewBuilder _ inside: () -> some View) -> some View {
        if let url = made.place {
            Link(destination: url) { inside().multilineTextAlignment(.leading).contentShape(.rect).accessibilityElement(children: .combine) }
        } else {
            inside().accessibilityElement(children: .combine)
        }
    }

    private func image(_ made: Glance.Made) -> UIImage? {
        made.picture.flatMap(pictures.file).flatMap { UIImage(contentsOfFile: $0.path) }
    }
}

extension Glance.Made {
    /// 이름 아래 한 줄. 할 말이 없으면 파일 이름.
    var detail: String? { line != title ? line : file }
}

/// 결과의 그림. 글이 든 것은 위쪽부터 보인다.
private struct Thumb: View {
    let image: UIImage
    let made: Glance.Made
    let corner: CGFloat
    @Environment(\.widgetRenderingMode) private var mode

    var body: some View {
        let shape = RoundedRectangle(cornerRadius: corner, style: .circular)
        Color.clear
            .overlay(alignment: made.kind == Show.Kind.image.rawValue ? .center : .top) {
                Image(uiImage: image).resizable().widgetAccentedRenderingMode(.fullColor).scaledToFill()
            }
            .clipShape(shape)
            .overlay { shape.strokeBorder(Ink(mode).line, lineWidth: 0.5) }
            .accessibilityHidden(true)
    }
}

/// 그림이 없는 결과의 갈래.
private struct Face: View {
    let made: Glance.Made
    let side: CGFloat
    @Environment(\.widgetRenderingMode) private var mode

    static func corner(_ side: CGFloat) -> CGFloat { min(24, side * 0.36) }

    var body: some View {
        RoundedRectangle(cornerRadius: Self.corner(side), style: .circular)
            .fill(Ink(mode).fill)
            .frame(width: side, height: side)
            .overlay { Glyph(icon, side * 0.46, .medium).foregroundStyle(Ink(mode).strong) }
            .accessibilityHidden(true)
    }

    private var icon: Icon {
        switch made.file?.split(separator: ".").last?.lowercased() ?? "" {
        case "csv", "tsv", "xls", "xlsx", "numbers": return .table
        case "ppt", "pptx", "key": return .slide
        case "py", "js", "ts", "swift", "json", "sh", "css", "yaml", "yml", "command": return .code
        case "md", "txt", "doc", "docx", "pdf", "hwp", "hwpx", "rtf", "pages": return .text
        default: break
        }
        return switch Show.Kind(rawValue: made.kind) {
        case .page: .web
        case .image, .pair: .photo
        case .video: .film
        case .audio: .wave
        case .pdf, .doc: .text
        default: .check
        }
    }
}
#endif
