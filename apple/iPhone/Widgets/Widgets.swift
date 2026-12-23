import SwiftUI
import WidgetKit

@main
struct Widgets: WidgetBundle {
    var body: some Widget {
        TurnWidget()
    }
}

/// 내 차례가 몇 개인지.
struct TurnWidget: Widget {
    var body: some WidgetConfiguration {
        StaticConfiguration(kind: "turn", provider: Turns()) { _ in
            Text("plop").containerBackground(.background, for: .widget)
        }
    }
}

struct Turn: TimelineEntry {
    let date: Date
}

struct Turns: TimelineProvider {
    func placeholder(in _: Context) -> Turn { Turn(date: .now) }
    func getSnapshot(in _: Context, completion: @escaping (Turn) -> Void) { completion(Turn(date: .now)) }
    func getTimeline(in _: Context, completion: @escaping (Timeline<Turn>) -> Void) {
        completion(Timeline(entries: [Turn(date: .now)], policy: .never))
    }
}
