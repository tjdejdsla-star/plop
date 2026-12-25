import PlopDesign
import SwiftUI

/// 줄이 많은 목록. 보이는 줄만 만든다. 아이폰에서는 줄에 `slides` 를 붙이면 옆으로 밀 수 있다.
struct Lines<Content: View>: View {
    private let content: Content
    @Environment(\.pageName) private var name
    @Environment(\.isOverTabs) private var isOverTabs

    init(@ViewBuilder content: () -> Content) { self.content = content() }

    var body: some View {
        #if os(iOS)
        rolling
            .slideRoom()
            .lifts()
        #else
        rolling
        #endif
    }

    private var rolling: some View {
        ScrollView {
            LazyVStack(alignment: .leading, spacing: 0) {
                if let name { PageName(name).padding(.horizontal, Space.medium) }
                content
            }
            #if os(macOS)
            .dropSelection()
            #endif
            .frame(maxWidth: Extent.home)
            .padding(.horizontal, Space.small)
            .padding(.bottom, isOverTabs ? 52 : Space.large)
            .frame(maxWidth: .infinity)
        }
        .livelyScroll()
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
