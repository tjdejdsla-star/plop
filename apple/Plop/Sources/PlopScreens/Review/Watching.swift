import PlopStore
import SwiftUI

extension View {
    /// 보이는 동안 이 선반을 쥐고 새것으로 맞춘다. 쥔 쪽이 없으면 선반은 사라지고, 아래 화면은 비어 있는 새 선반을 보게 된다.
    func watching<T>(_ shelf: Shelf<T>?) -> some View { task(id: shelf.map(ObjectIdentifier.init)) { await shelf?.watch() } }
}
