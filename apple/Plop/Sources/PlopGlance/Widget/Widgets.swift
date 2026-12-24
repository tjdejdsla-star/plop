#if os(iOS)
import PlopDesign
import SwiftUI
import WidgetKit

/// 위젯이 보일 한 순간.
public nonisolated struct Moment: TimelineEntry {
    public let date: Date
    public let kept: Kept
}

/// 앱이 적어 둔 쪽지를 보이고, 15분마다 스스로 한 번 들여다본다. 앱에서 달라지면 앱이 바로 깨운다.
public nonisolated struct Clock: TimelineProvider {
    /// 결과의 그림까지 챙긴다.
    var hasPictures = false

    public func placeholder(in context: Context) -> Moment { Moment(date: .now, kept: .sample) }

    public func getSnapshot(in context: Context, completion: @escaping (Moment) -> Void) {
        completion(Moment(date: .now, kept: context.isPreview ? .sample : Kept.read() ?? .sample))
    }

    public func getTimeline(in context: Context, completion: @escaping (Timeline<Moment>) -> Void) {
        // iOS 가 준 신호는 어느 줄에서 불러도 된다
        nonisolated(unsafe) let done = completion
        Task { [hasPictures] in
            let kept = await Kept.fresh()
            if hasPictures, kept.trouble == nil { await Pictures().fill(kept.glance.makes) }
            done(Timeline(entries: [Moment(date: .now, kept: kept)], policy: .after(.now + (kept.isStale ? 5 : 15) * 60)))
        }
    }
}

public struct NowWidget: Widget {
    public init() {}

    public var body: some WidgetConfiguration {
        StaticConfiguration(kind: "plop.now", provider: Clock()) { NowPlate(kept: $0.kept) }
            .configurationDisplayName(say("지금"))
            .description(say("지금 하는 일이 어디까지 왔는지, 다음에 무엇을 하는지 보여 줘요."))
            .supportedFamilies([.systemSmall, .systemMedium, .systemLarge, .accessoryRectangular, .accessoryInline])
    }
}

private struct NowPlate: View {
    let kept: Kept
    @Environment(\.widgetFamily) private var family

    var body: some View {
        Group {
            switch family {
            case .accessoryInline: LineFace(kept: kept)
            case .accessoryRectangular: BarFace(kept: kept)
            case .systemMedium: NowFace(kept: kept, size: .medium)
            case .systemLarge: NowFace(kept: kept, size: .large)
            default: NowFace(kept: kept, size: .small)
            }
        }
        .plate(kept.spot)
    }
}

public struct TurnWidget: Widget {
    public init() {}

    public var body: some WidgetConfiguration {
        StaticConfiguration(kind: "plop.turns", provider: Clock()) { TurnPlate(kept: $0.kept) }
            .configurationDisplayName(say("내 차례"))
            .description(say("내가 답하거나 할 일을 보여 줘요. 동그라미를 누르면 끝냄으로 바뀌어요."))
            .supportedFamilies(Novel.reply.isIn ? [.systemSmall, .systemMedium, .systemLarge] : [.systemSmall, .systemMedium])
    }
}

private struct TurnPlate: View {
    let kept: Kept
    @Environment(\.widgetFamily) private var family

    var body: some View {
        TurnFace(kept: kept, size: family == .systemSmall ? .small : family == .systemLarge ? .large : .medium)
            .plate(kept.trouble == .alone ? Spot.pair : Spot.turns)
    }
}

public struct MadeWidget: Widget {
    public init() {}

    public var body: some WidgetConfiguration {
        StaticConfiguration(kind: "plop.made", provider: Clock(hasPictures: true)) { MadePlate(kept: $0.kept) }
            .configurationDisplayName(say("결과"))
            .description(say("plop 이 만든 것을 보여 줘요. 누르면 그 결과가 열려요."))
            .supportedFamilies([.systemMedium, .systemLarge])
    }
}

private struct MadePlate: View {
    let kept: Kept
    @Environment(\.widgetFamily) private var family

    var body: some View {
        MadeFace(kept: kept, size: family == .systemLarge ? .large : .medium).plate(kept.trouble == .alone ? Spot.pair : Spot.projects)
    }
}

public struct DropWidget: Widget {
    public init() {}

    public var body: some WidgetConfiguration {
        StaticConfiguration(kind: "plop.drop", provider: Clock()) { RoundFace(kept: $0.kept).plate($0.kept.ring) }
            .configurationDisplayName("plop")
            .description(say("하는 일이 얼마나 왔는지 고리로, 내 차례는 수로 보여 줘요. 쉴 때 누르면 바로 쓸 수 있어요."))
            .supportedFamilies([.accessoryCircular])
    }
}

/// 제어 센터, 잠금 화면 아래의 단추, 동작 버튼.
public struct WriteControl: ControlWidget {
    public init() {}

    public var body: some ControlWidgetConfiguration {
        StaticControlConfiguration(kind: "plop.write") {
            ControlWidgetButton(action: WriteIntent()) { Label(say("plop 에 쓰기"), systemImage: "square.and.pencil") }
        }
        .displayName(LocalizedStringResource("plop 에 쓰기", bundle: .atURL(Bundle.module.bundleURL)))
        .description(LocalizedStringResource("plop 앱을 열고 바로 쓸 수 있는 칸을 띄워요.", bundle: .atURL(Bundle.module.bundleURL)))
    }
}

extension View {
    fileprivate func plate(_ url: URL?) -> some View {
        widgetURL(url)
            .dynamicTypeSize(...DynamicTypeSize.accessibility1)
            .containerBackground(for: .widget) { Plate() }
    }
}
#endif
