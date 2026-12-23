#if os(iOS)
import PlopData
import PlopDesign
import SwiftUI
import WidgetKit

/// "결과" 위젯. 가장 새 결과를 크게, 그 앞의 것을 줄로.
struct MadeFace: View {
    enum Size { case medium, large }
    let kept: Kept
    let size: Size
    var pictures = Pictures()
    @Environment(\.widgetRenderingMode) private var mode

    private var makes: [Glance.Made] { kept.glance.makes }
    private var ink: Ink { Ink(mode) }

    var body: some View {
        if kept.trouble == .alone {
            kept.lonely
        } else if let first = makes.first {
            switch size {
            case .medium: medium(first)
            case .large: large(first)
            }
        } else {
            Quiet(words: say("아직 결과가 없어요"), sub: say("일이 끝나면 여기에 보여요"), icon: .made)
        }
    }

    private func medium(_ made: Glance.Made) -> some View {
        open(
            HStack(spacing: Space.medium) {
                picture(made).frame(width: 112).frame(maxHeight: .infinity).clipShape(.rect(cornerRadius: 12, style: .continuous))
                VStack(alignment: .leading, spacing: 6) {
                    Heading(title: say("결과"), isStale: kept.isStale)
                    Text(made.line.bound).type(.row, .semibold).foregroundStyle(ink.strong).lineLimit(3)
                    Spacer(minLength: 0)
                    under(made)
                }
            }, made)
    }

    private func large(_ made: Glance.Made) -> some View {
        VStack(alignment: .leading, spacing: 10) {
            open(
                VStack(alignment: .leading, spacing: 8) {
                    Heading(title: say("결과"), isStale: kept.isStale)
                    picture(made).frame(maxWidth: .infinity).frame(minHeight: 90, maxHeight: .infinity).clipShape(.rect(cornerRadius: 14, style: .continuous))
                    Text(made.line.bound).type(.row, .semibold).foregroundStyle(ink.strong).lineLimit(2)
                    under(made)
                }, made)
            if makes.count > 1 { ink.line.frame(height: 1) }
            ForEach(makes.dropFirst().prefix(2)) { made in
                open(
                    HStack(spacing: 10) {
                        picture(made).frame(width: 34, height: 34).clipShape(.rect(cornerRadius: 8, style: .continuous))
                        VStack(alignment: .leading, spacing: 1) {
                            Text(made.line.bound).type(.sub, .medium).foregroundStyle(ink.text).lineLimit(1)
                            under(made)
                        }
                        Spacer(minLength: 0)
                    }, made)
            }
        }
    }

    private func under(_ made: Glance.Made) -> some View {
        HStack(spacing: 6) {
            if made.isFresh { Circle().fill(ink.strong).frame(width: 6, height: 6).accessibilityLabel(say("새 결과")) }
            Text(made.title).type(.sub).foregroundStyle(ink.faint).lineLimit(1)
            if let at = made.at { Text(at, style: Calendar.current.isDateInToday(at) ? .time : .date).type(.tag).foregroundStyle(ink.faint).lineLimit(1).layoutPriority(1) }
        }
    }

    @ViewBuilder private func open(_ inside: some View, _ made: Glance.Made) -> some View {
        if let url = made.place { Link(destination: url) { inside.multilineTextAlignment(.leading).contentShape(.rect).accessibilityElement(children: .combine) } } else { inside }
    }

    /// 그림이 없으면 종류를 그린다.
    @ViewBuilder private func picture(_ made: Glance.Made) -> some View {
        if let image = made.picture.flatMap(pictures.file).flatMap({ UIImage(contentsOfFile: $0.path) }) {
            Color.clear.overlay { Image(uiImage: image).resizable().widgetAccentedRenderingMode(.fullColor).scaledToFill() }
                .accessibilityHidden(true)
        } else {
            ink.fill.overlay { Glyph(Self.icon(made.kind), 20).foregroundStyle(ink.muted) }.accessibilityHidden(true)
        }
    }

    private static func icon(_ kind: String) -> Icon {
        switch Show.Kind(rawValue: kind) {
        case .page: .web
        case .image, .pair: .photo
        case .video, .audio: .wave
        case .pdf: .rich
        case .doc: .text
        default: .file
        }
    }
}
#endif
