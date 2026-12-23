import Foundation

extension Taste {
    /// 글자를 한 단계 크게(1)나 작게(-1). nil 이면 처음 크기로. 설정의 "글자 크기"와 같은 값이다.
    @MainActor public static func zoom(_ by: Int?) {
        let kept = UserDefaults.standard
        guard let by else { return kept.removeObject(forKey: Key.size) }
        let now = kept.string(forKey: Key.size).flatMap(Size.init) ?? .first
        let at = (Size.all.firstIndex(of: now) ?? 0) + by
        if Size.all.indices.contains(at) { kept.set(Size.all[at].rawValue, forKey: Key.size) }
    }
}
