import PlopDesign
import PlopScreens
import PlopStore
import SwiftUI

@main struct PlopPhone: App {
    @State private var computers = Paired.computers()

    var body: some Scene {
        WindowGroup { PhoneRoot(computers: computers) }
    }
}

/// 이어 둔 컴퓨터들.
enum Paired {
    static func computers() -> Computers {
        #if DEBUG
        Trial.computers()
        #else
        Computers(keeping: .applicationSupportDirectory) { _ in nil }
        #endif
    }

    static var place: Place? {
        #if DEBUG
        Shot.current.flatMap { Place($0.name) } ?? Trial.place
        #else
        nil
        #endif
    }
}
