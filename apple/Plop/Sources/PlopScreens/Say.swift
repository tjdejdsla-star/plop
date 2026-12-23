import Foundation

/// 보이는 말. `say("보내기")` 로 적은 것은 `tools/words.py` 가 모아 사전에 싣는다. 영어는 `Plop/Words/` 에 적는다.
public nonisolated func say(_ words: String.LocalizationValue) -> String { String(localized: words, bundle: .module) }
