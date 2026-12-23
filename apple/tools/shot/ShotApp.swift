// 갤러리를 찍기 위한 작은 앱. 배포하지 않는다. tools/shot.sh 가 짓고 켠다.
import PlopDesign
import SwiftUI

/// 찍을 화면. 이름이 check 면 사진 대신 스스로 살핀다.
private struct Stage: View {
    let shot: Shot?

    var body: some View {
        if shot?.name == "check" { CheckView() } else { Gallery(name: shot?.name ?? "tones") }
    }
}

#if os(macOS)
@main enum ShotApp {
    static func main() {
        guard let shot = Shot.current else { return print("쓰는 법: -shot 쪽이름") }
        shot.run { Stage(shot: shot) }
    }
}
#else
@main struct ShotApp: App {
    var body: some Scene {
        WindowGroup { Stage(shot: .current).shotLook() }
    }
}
#endif
