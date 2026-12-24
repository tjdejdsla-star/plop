import PlopWater
import SwiftUI

/// 물방울과 답과 줄을 위에서부터 놓는다. 자리가 바뀌는 동안 장마다 다시 놓는다: 시스템의 움직임에 맡기면 물은 끝난 자리로 먼저 가고 글은 뒤따라가, 글이 말풍선 밖에 놓인다.
struct HomeColumn<Answer: View, Lines: View>: View, Animatable {
    private var top: CGFloat, radius: CGFloat, gap: CGFloat, rows: CGFloat
    private let answer: Answer, lines: Lines

    init(_ fit: HomeFit, @ViewBuilder answer: () -> Answer, @ViewBuilder lines: () -> Lines) {
        (top, radius, gap, rows) = (fit.top, fit.radius, fit.gap, fit.rows)
        self.answer = answer()
        self.lines = lines()
    }

    var animatableData: AnimatablePair<AnimatablePair<CGFloat, CGFloat>, AnimatablePair<CGFloat, CGFloat>> {
        get { .init(.init(top, radius), .init(gap, rows)) }
        set { (top, radius, gap, rows) = (newValue.first.first, newValue.first.second, newValue.second.first, newValue.second.second) }
    }

    var body: some View {
        VStack(spacing: 0) {
            WaterHome(radius: radius).holdsSwipe().padding(.top, max(0, top))
            Color.clear
                .frame(height: max(0, gap))
                .overlay(alignment: .top) { answer.padding(.top, HomeFit.over) }
                .zIndex(1)
            lines.frame(height: max(0, rows), alignment: .top)
        }
    }
}
