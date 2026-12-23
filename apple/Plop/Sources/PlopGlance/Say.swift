import Foundation

/// 위젯과 확장이 보이는 말. 앱의 사전은 크기가 커서 작은 것을 따로 둔다. 영어는 `Words/PlopGlance.json`.
nonisolated func say(_ words: String.LocalizationValue) -> String { String(localized: words, bundle: .module) }

extension String {
    /// "4일이" 가 "4" 와 "일이" 로 갈라지지 않게 숫자와 로마자를 뒤의 한글에 붙인다. 위젯은 좁아 자주 갈라진다.
    nonisolated var bound: String { replacing(#/([0-9A-Za-z])(?=[가-힣])/#) { "\($0.output.1)\u{2060}" } }
}
