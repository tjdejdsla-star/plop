import SwiftUI

/// 잠깐 뜨는 알림. 아이폰은 엄지와 글자판을 피해 맨 위에, Mac 은 아래에 뜬다. 지우기와 보관은 묻지 않고 바로 한 뒤 7초 동안 되돌릴 수 있게 한다.
/// `@State private var toasts = Toasts()` 를 맨 바깥에서 갖고 `toasts(_:)` 로 붙인다.
@Observable public final class Toasts {
    struct Item: Equatable {
        let id = UUID()
        let words: String
        let button: String
        let undo: (() -> Void)?
        /// 단추가 데려가는 곳이 있으면 줄 어디를 눌러도 간다. 되돌리기는 단추로만 한다.
        var isWay = false
        static func == (left: Item, right: Item) -> Bool { left.id == right.id }
    }

    private(set) var now: Item?
    @ObservationIgnored private var clock: Task<Void, Never>?
    /// 되돌릴 수 있는 시간(초).
    public static let undoTime = 7.0

    public init() {}

    /// undo 를 주면 되돌리기 단추가 붙고 7초, 아니면 잠깐 보인다.
    public func show(_ words: String, undo: (() -> Void)? = nil) {
        show(Item(words: words, button: String(localized: "되돌리기", bundle: .module), undo: undo))
    }

    /// 되돌리기가 아닌 단추. "새 판이 있어요 · 올리기"
    public func show(_ words: String, _ button: String, isWay: Bool = false, press: @escaping () -> Void) {
        show(Item(words: words, button: button, undo: press, isWay: isWay))
    }

    private func show(_ item: Item) {
        now = item
        AccessibilityNotification.Announcement(item.words).post()
        wait(item.undo == nil ? pick(2.5, 2) : Self.undoTime)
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
    /// 알림이 뜨는 자리. Mac 에서 안에 아래 막대(`bottomBar`)가 있으면 막대 바로 위에 뜬다.
    func toasts(_ toasts: Toasts) -> some View {
        #if os(iOS)
        overlay(alignment: .top) { ToastPlace(toasts: toasts) }
        #else
        overlayPreferenceValue(BottomBarPlace.self) { bars in
            GeometryReader { space in
                let middle = space.size.width / 2
                let under = bars.map { space[$0] }.filter { $0.minX < middle + ToastPlace.reach && $0.maxX > middle - ToastPlace.reach }
                ToastPlace(toasts: toasts)
                    .padding(.bottom, under.map(\.minY).min().map { max(0, space.size.height - $0) } ?? 28 - Space.medium)
                    .frame(maxWidth: .infinity, maxHeight: .infinity, alignment: .bottom)
            }
        }
        #endif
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
                    .transition(.offset(y: pick(14, -14)).combined(with: .opacity))
            }
        }
        .padding(.horizontal, Space.large)
        .padding(pick(.bottom, .top), pick(Space.medium, 6))
        .animation(Move.small, value: toasts.now)
        .lively(toasts.now)
    }

    private func plate(_ item: Toasts.Item) -> some View {
        HStack(spacing: Space.medium) {
            Text(item.words)
                .type(pick(13, 15.5), .medium)
                .foregroundStyle(Tone.strong)
                .lineLimit(3)
                .frame(maxWidth: isMac ? nil : .infinity, alignment: .leading)
            if let undo = item.undo {
                back(item.button, undo).fixedSize()
            }
        }
        .padding(.leading, pick(18, 16))
        .padding(.trailing, item.undo == nil ? pick(18, 16) : pick(18, 9))
        .padding(.vertical, 8)
        .frame(minHeight: pick(40, 50))
        .frame(maxWidth: Self.reach * 2)
        .fixedSize(horizontal: isMac, vertical: true)
        .background(Tone.page, in: .bubble)
        // 바탕과 반대되는 판. 안의 글과 단추도 그 판에 맞춘다
        .environment(\.colorScheme, scheme == .dark ? .light : .dark)
        .shadow(color: .black.opacity(pick(0.18, 0.14)), radius: pick(12, 14), y: pick(6, 5))
        .contentShape(.bubble)
        // 갈 곳이 있으면 가고, 없으면 걷기만 한다
        .onTapGesture {
            toasts.hide()
            if item.isWay { item.undo?() }
        }
        .onHover { toasts.hold($0) }
    }

    @ViewBuilder private func back(_ words: String, _ undo: @escaping () -> Void) -> some View {
        let act = {
            toasts.hide()
            undo()
        }
        if isMac {
            Button(action: act) { Text(words).type(13, .bold).foregroundStyle(Tone.strong).contentShape(.rect) }.buttonStyle(.plain)
        } else {
            GlassButton(words, size: .small, action: act)
        }
    }
}
