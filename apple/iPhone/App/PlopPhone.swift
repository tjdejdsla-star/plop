import PlopDesign
import PlopGlance
import PlopLink
import PlopScreens
import PlopStore
import SwiftUI

@main struct PlopPhone: App {
    @UIApplicationDelegateAdaptor private var hooks: Hooks

    var body: some Scene {
        WindowGroup {
            #if DEBUG
            if let page = Paired.gallery { GlanceGallery(page).shotLook() } else { Again(hooks.links.computers) { PhoneRoot(hooks) } }
            #else
            PhoneRoot(hooks)
            #endif
        }
        .backgroundTask(.appRefresh(Hooks.refresh)) { await hooks.refresh() }
    }
}

/// 이어 둔 컴퓨터들.
enum Paired {
    /// 짝지은 컴퓨터에 정말로 잇는가. 시험판은 `-link YES` 일 때만 그렇다.
    nonisolated static var isReal: Bool {
        #if DEBUG
        Trial.links
        #else
        true
        #endif
    }

    static func links() -> Links {
        #if DEBUG
        if !isReal { return Links(around: Trial.computers()) }
        #endif
        let version = Bundle.main.object(forInfoDictionaryKey: "CFBundleShortVersionString") as? String ?? ""
        return Links(keeping: .plop, as: Phone(name: UIDevice.current.name, app: version))
    }

    /// 내 Apple 계정의 컴퓨터가 잇는 말을 놓아 두는 자리.
    static var family: (any Kindred)? {
        #if DEBUG
        Trial.family
        #else
        KindredKeychain.plop
        #endif
    }

    #if DEBUG
    /// `tools/shot.sh phone widgets/home` 처럼 위젯의 모습을 찍을 때.
    static var gallery: String? {
        Shot.current.flatMap { $0.name.hasPrefix("widgets") ? $0.name.split(separator: "/").dropFirst().first.map(String.init) ?? "home" : nil }
    }
    #endif

    /// 찍을 때 서랍을 연 채로 켠다.
    static var isDrawerOpen: Bool {
        #if DEBUG
        Shot.current?.name == "drawer"
        #else
        false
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
