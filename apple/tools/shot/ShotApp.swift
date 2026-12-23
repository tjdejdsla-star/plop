// 갤러리를 찍기 위한 작은 앱. 배포하지 않는다. tools/shot.sh 가 짓고 켠다.
import PlopDesign
import SwiftUI

#if os(macOS)
@main enum ShotApp {
    static func main() {
        guard let shot = Shot.current else { return print("쓰는 법: -shot 쪽이름") }
        shot.run { Gallery(name: shot.name) }
    }
}
#else
@main struct ShotApp: App {
    var body: some Scene {
        WindowGroup { Gallery(name: Shot.current?.name ?? "tones").shotLook() }
    }
}
#endif
