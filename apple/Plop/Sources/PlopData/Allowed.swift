import Foundation

/// 일의 기록 가운데 물어보지 않고 허용한 것을 적은 줄. 하나하나 보일 만한 것이 아니라 묶어서 센다.
public enum Allowed {
    /// 그런 줄이면 무엇을 허용했는지. "자동 허용: 까닭 · 명령" 에서 까닭만. 걷지 않은 글을 넣어야 한다(`Plain` 은 이런 줄을 통째로 버린다).
    public static func what(_ note: String) -> String? {
        guard let mark = note.prefixMatch(of: /\s*(?:자동 허용|기억한 허락|모두 맡기기|허용함|허용|허락받음|허락)\s*:\s*(?:안전선\s*:\s*)?/) else { return nil }
        let why = note[mark.range.upperBound...]
        return Plain.line(String(why.firstRange(of: " · ").map { why[..<$0.lowerBound] } ?? why)) ?? say("명령 하나")
    }
}
