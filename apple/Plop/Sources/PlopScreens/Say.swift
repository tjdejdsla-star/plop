import Foundation

/// 보이는 말. `say("보내기")` 로 적은 것은 `tools/words.py` 가 모아 사전에 싣는다. 영어는 `Plop/Words/` 에 적는다.
public nonisolated func say(_ words: String.LocalizationValue) -> String { String(localized: words, bundle: .module) }

/// 하나를 가리키는 말. 우리말은 하나든 여럿이든 "메모" 이지만 영어는 Note 와 Notes 로 다르다. 영어는 `Resources/One.xcstrings` 에 손으로 적는다.
public nonisolated func sayOne(_ word: String.LocalizationValue) -> String { String(localized: word, table: "One", bundle: .module) }
