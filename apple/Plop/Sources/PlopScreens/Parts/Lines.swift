import PlopDesign
import SwiftUI

/// 줄이 많은 목록. 보이는 줄만 만든다.
/// 아이폰은 시스템의 목록을 쓴다. 줄을 옆으로 밀어 고정하고 지우는 것(`swipeActions`)이 거기에만 있다.
struct Lines<Content: View>: View {
    private let content: Content

    #if os(iOS)
    @Environment(\.pageName) private var name
    #endif

    init(@ViewBuilder content: () -> Content) { self.content = content() }

    var body: some View {
        #if os(iOS)
        List {
            Group {
                if let name { PageName(name).padding(.horizontal, Space.medium) }
                content
            }
                .listRowInsets(EdgeInsets(top: 0, leading: Space.small, bottom: 0, trailing: Space.small))
                .listRowSeparator(.hidden)
                // 비치는 바탕이면 길게 눌러 떠오른 줄에 아래 줄의 글이 겹쳐 보인다
                .listRowBackground(Tone.page)
        }
        .listStyle(.plain)
        .scrollContentBackground(.hidden)
        .environment(\.defaultMinListRowHeight, 0)
        .lifts()
        #else
        ScrollView {
            LazyVStack(alignment: .leading, spacing: 0) { content }
                .dropSelection()
                .frame(maxWidth: Extent.home)
                .padding(.horizontal, Space.small)
                .padding(.bottom, Space.large)
                .frame(maxWidth: .infinity)
        }
        .livelyScroll()
        #endif
    }
}

/// 목록이 오기 전의 뼈대. 목록과 같은 자리에서 시작해, 다 왔을 때 줄이 옮겨 앉지 않는다.
struct LinesWait: View {
    var body: some View {
        SkeletonRows()
            .frame(maxWidth: Extent.home)
            .padding(.horizontal, Space.small)
            .frame(maxWidth: .infinity, maxHeight: .infinity, alignment: .top)
    }
}

extension View {
    /// 줄을 옆으로 밀면 나오는 것(아이폰). Mac 의 목록에는 미는 손짓이 없는데 붙여 두기만 해도 줄마다 시간이 들어서,
    /// 줄이 많은 목록을 굴릴 때 한 장이 2ms 늦어졌다.
    @ViewBuilder func slides<Actions: View>(_ edge: HorizontalEdge, @ViewBuilder _ actions: () -> Actions) -> some View {
        #if os(iOS)
        swipeActions(edge: edge, content: actions)
        #else
        self
        #endif
    }
}
