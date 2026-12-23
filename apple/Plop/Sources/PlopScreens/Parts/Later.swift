import PlopDesign
import SwiftUI

/// 아직 쓰지 않은 화면의 자리. 모든 화면이 채워지면 이 파일은 없어진다.
struct Later: View {
    let name: String

    init(_ name: String) { self.name = name }

    var body: some View { Leaf(name) { Blank(name, .write) } }
}
