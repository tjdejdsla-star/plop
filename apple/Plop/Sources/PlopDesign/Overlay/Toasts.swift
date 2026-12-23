import SwiftUI

/// 아래에 잠깐 뜨는 알림. 지우기와 보관은 묻지 않고 바로 한 뒤 7초 동안 되돌릴 수 있게 한다.
/// `@State private var toasts = Toasts()` 를 맨 바깥에서 갖고 `toasts(_:)` 로 붙인다.
@Observable public final class Toasts {
    struct Item: Equatable {
        let id = UUID()
        let words: String
        let undo: (() -> Void)?
        static func == (left: Item, right: Item) -> Bool { left.id == right.id }
    }

    private(set) var now: Item?
    @ObservationIgnored private var clock: Task<Void, Never>?
    /// 되돌릴 수 있는 시간(초).
    public static let undoTime = 7.0

    public init() {}

    /// undo 를 주면 되돌리기 단추가 붙고 7초, 아니면 3초 보인다.
    public func show(_ words: String, undo: (() -> Void)? = nil) {
        now = Item(words: words, undo: undo)
        AccessibilityNotification.Announcement(words).post()
        wait(undo == nil ? 3 : Self.undoTime)
    }

    public func hide() {
        clock?.cancel()
        now = nil
    }

    /// 마우스가 올라가 있는 동안은 사라지지 않는다.
    func hold(_ holding: Bool) {
        clock?.cancel()
        if !holding, let now { wait(now.undo == nil ? 1.5 : 3) }
    }

    private func wait(_ seconds: Double) {
        clock?.cancel()
        clock = Task { [weak self] in
            try? await Task.sleep(for: .seconds(seconds))
            if !Task.isCancelled { self?.now = nil }
        }
    }
}

public extension View {
    /// 알림이 뜨는 자리. 안에 아래 막대(`bottomBar`)가 있으면 막대 바로 위에 뜬다.
    func toasts(_ toasts: Toasts) -> some View {
        overlayPreferenceValue(BottomBarPlace.self) { bars in
            GeometryReader { space in
                let middle = space.size.width / 2
                let under = bars.map { space[$0] }.filter { $0.minX < middle + ToastPlace.reach && $0.maxX > middle - ToastPlace.reach }
                ToastPlace(toasts: toasts)
                    .padding(.bottom, max(0, space.size.height - (under.map(\.minY).min() ?? .infinity)))
                    .frame(maxWidth: .infinity, maxHeight: .infinity, alignment: .bottom)
            }
        }
    }
}

private struct ToastPlace: View {
    /// 가운데에서 옆으로 닿는 데까지.
    static let reach: CGFloat = 230
    let toasts: Toasts
    @Environment(\.colorScheme) private var scheme

    var body: some View {
        ZStack {
            if let item = toasts.now {
                plate(item)
                    .id(item.id)
                    .transition(.offset(y: 14).combined(with: .opacity))
            }
        }
        .padding(.horizontal, Space.large)
        .padding(.bottom, Space.medium)
        .animation(Move.small, value: toasts.now)
        .lively(toasts.now)
    }

    private func plate(_ item: Toasts.Item) -> some View {
        HStack(spacing: Space.medium) {
            Text(item.words)
                .type(.row, .medium)
                .foregroundStyle(Tone.strong)
                .lineLimit(3)
                .frame(maxWidth: isMac ? nil : .infinity, alignment: .leading)
            if let undo = item.undo {
                GlassButton(String(localized: "되돌리기", bundle: .module), size: .small) {
                    toasts.hide()
                    undo()
                }
                .fixedSize()
            }
        }
        .padding(.leading, 18)
        .padding(.trailing, item.undo == nil ? 18 : 9)
        .padding(.vertical, 8)
        .frame(minHeight: pick(44, 52))
        .frame(maxWidth: Self.reach * 2)
        .fixedSize(horizontal: isMac, vertical: true)
        .background(Tone.page, in: .bubble)
        // 바탕과 반대되는 판. 안의 글과 단추도 그 판에 맞춘다
        .environment(\.colorScheme, scheme == .dark ? .light : .dark)
        .shadow(color: .black.opacity(0.14), radius: 14, y: 5)
        .onHover { toasts.hold($0) }
    }
}
