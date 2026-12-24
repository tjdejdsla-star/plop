#if os(macOS)
import SwiftUI

/// Mac 만의 꼴이 따로 있는 화면. 나머지는 두 앱이 함께 쓰는 것을 그대로 보인다.
struct PlaceDesk<Shared: View>: View {
    private let place: Place
    private let shared: Shared

    init(_ place: Place, @ViewBuilder shared: () -> Shared) {
        self.place = place
        self.shared = shared()
    }

    var body: some View {
        switch place {
        case .memos, .tips: MemosDesk()
        case .memo(let id): MemoDesk(id)
        case .tip(let id): TipDesk(id)
        case .auto: AutoDesk()
        case .calendar: DaysDesk()
        case .brains: BrainsDesk()
        case .booking(let id): if let id { BookingDesk(id) } else { BookingStart() }
        case .addon(let id): AddonDesk(id)
        case .watch(let id): SignalDesk(id)
        case .memory(let id): MemoryDesk(id)
        default: shared
        }
    }
}
#endif
