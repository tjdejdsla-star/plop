import Foundation
import PlopStore

public extension Plop {
    /// 앱 밖에서 건넨 파일을 그 자리의 쓰는 칸에 붙인다. 붙이지 못한 것은 짧은 알림으로 말한다.
    func hand(_ files: [URL], to target: Target) { Clip(pen: pens[target], plop: self).take(files) }
}
