import Foundation

/// 위젯과 확장이 보이는 말. 앱의 사전은 크기가 커서 작은 것을 따로 둔다. 영어는 `Words/PlopGlance.json`.
nonisolated func say(_ words: String.LocalizationValue) -> String { String(localized: words, bundle: .module) }
