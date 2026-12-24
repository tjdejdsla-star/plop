import PlopDesign
import SwiftUI

/// 권한 단계를 고르는 낮은 알약들. 고른 칸이 종이색으로 떠 있다.
///
///     LevelBar($show, [.init(.all, say("모두")), .init(.full, "Super", .shield)])
struct LevelBar<Value: Hashable>: View {
    struct Stop: Identifiable {
        let id: Value
        let name: String
        let icon: Icon?

        init(_ id: Value, _ name: String, _ icon: Icon? = nil) { (self.id, self.name, self.icon) = (id, name, icon) }
    }

    @Binding private var chosen: Value
    private let stops: [Stop]

    init(_ chosen: Binding<Value>, _ stops: [Stop]) {
        _chosen = chosen
        self.stops = stops
    }

    var body: some View {
        HStack(spacing: 2) {
            ForEach(stops) { stop in
                Button { if stop.id != chosen { chosen = stop.id } } label: { face(stop, on: stop.id == chosen) }
                    .buttonStyle(.plain)
                    .spot(stop.id == chosen)
                    .accessibilityAddTraits(stop.id == chosen ? .isSelected : [])
            }
        }
        .dropSelection(.horizontal, radius: 100, tone: Tone.page)
        .padding(2)
        .background(Tone.fill, in: Capsule())
        .feel(chosen)
    }

    private func face(_ stop: Stop, on: Bool) -> some View {
        HStack(spacing: 4) {
            if let icon = stop.icon { Glyph(icon, 10).accessibilityHidden(true) }
            Text(stop.name).type(.sub, on ? .semibold : .medium).lineLimit(1)
        }
        .foregroundStyle(on ? Tone.strong : Tone.muted)
        .frame(maxWidth: .infinity)
        .frame(height: pick(28, 32))
        .contentShape(Capsule())
    }
}
