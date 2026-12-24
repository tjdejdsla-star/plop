import PlopData
import PlopDesign
import PlopStore
import SwiftUI

/// 서랍의 내용: 큰 자리들, 고정한 스레드, 요즘 스레드. 맨 아래 단추들은 `DrawerFoot`.
public struct DrawerList: View {
    private let isShown: Bool
    private let lead: String?
    @Environment(Plop.self) private var plop
    #if os(iOS)
    @State private var desk = SlideDesk()
    #endif

    /// 보이는 동안에만 스레드를 새것으로 맞춘다. 여닫을 때마다 긴 목록을 다시 그리지는 않는다.
    /// `lead` 는 미리 펼쳐 둘 프로젝트.
    public init(isShown: Bool, lead: String? = nil) { (self.isShown, self.lead) = (isShown, lead) }

    public var body: some View {
        let threads = plop.threads
        ScrollViewReader { reader in
            ScrollView {
                VStack(alignment: .leading, spacing: 0) {
                    DrawerHead()
                    DrawerMenu(isShown: isShown, lead: lead)
                    DrawerFirst()
                    DrawerThreads()
                }
                .padding(.horizontal, 27)
                .padding(.top, Space.large)
                .padding(.bottom, 20)
                // 손가락이 닿는 자리는 그림보다 넓어, 빈 오른쪽 끝을 눌러도 옆의 스레드가 열린다
                .overlay(alignment: .trailing) { Color.clear.frame(width: 18).contentShape(Rectangle()).onTapGesture {}.accessibilityHidden(true) }
                .dynamicTypeSize(...DynamicTypeSize.accessibility2)
            }
            .environment(\.reach, Reach { id in withAnimation(.spring(response: 0.42, dampingFraction: 0.86)) { reader.scrollTo(id) } })
        }
        .scrollIndicators(.hidden)
        .livelyScroll()
        #if os(iOS)
        .environment(\.slideDesk, desk)
        .onScrollPhaseChange { _, phase in if phase == .interacting { desk.open = nil } }
        .onChange(of: isShown) { desk.open = nil }
        #endif
        .refreshable { await threads.recent.reload() }
        .mask {
            VStack(spacing: 0) {
                Color.black.ignoresSafeArea()
                LinearGradient(colors: [.black, .clear], startPoint: .top, endPoint: .bottom).frame(height: 24)
            }
        }
        // 처음 열 때 빈 서랍이 보이지 않게 미리 한 번 가져온다
        .task(id: isShown) { if isShown { await threads.recent.watch() } else { threads.recent.know() } }
    }
}

/// 목록 속의 줄이 다 보이게 굴린다.
struct Reach {
    let to: (String) -> Void
    init(_ to: @escaping (String) -> Void) { self.to = to }
}

extension EnvironmentValues {
    @Entry var reach: Reach?
}

/// 묶음의 이름.
struct DrawerTitle: View {
    private let title: String

    init(_ title: String) { self.title = title }

    var body: some View {
        Text(title).type(.sub, .semibold).foregroundStyle(Tone.faint).frame(minHeight: 32).accessibilityAddTraits(.isHeader)
    }
}
