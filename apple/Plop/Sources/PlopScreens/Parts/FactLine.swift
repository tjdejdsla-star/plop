import PlopDesign
import SwiftUI

/// 이름과 값 한 줄("쓸 곳  결제 화면"). 이름의 너비가 같아 여럿을 쌓으면 값이 한 줄에 선다. 값이 없으면 아무것도 없다.
struct FactLine: View {
    private let name: String
    private let text: String
    @ScaledMetric(relativeTo: .footnote) private var width: CGFloat = 78

    init?(_ name: String, _ text: String?) {
        guard let text else { return nil }
        (self.name, self.text) = (name, text)
    }

    var body: some View {
        HStack(alignment: .firstTextBaseline, spacing: Space.medium) {
            Text(name).type(.sub).foregroundStyle(Tone.faint).frame(width: width, alignment: .leading)
            Text(text).type(.sub).foregroundStyle(Tone.text).frame(maxWidth: .infinity, alignment: .leading)
        }
        .accessibilityElement(children: .combine)
    }
}
