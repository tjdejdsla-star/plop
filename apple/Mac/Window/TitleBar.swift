import AppKit
import PlopDesign
import PlopScreens
import PlopStore
import PlopWater
import SwiftUI

/// 창 위: 로고, 온 길, 찾기, 칸 여닫기. 빈 데를 끌면 창이 따라온다.
struct TitleBar: View {
    let studio: Studio
    /// 창의 신호등 단추가 있나. 전체 화면에서는 숨는다.
    let hasLights: Bool
    @State private var spin = 0
    @Environment(Plop.self) private var plop

    static let height: CGFloat = 50
    private static let lights: CGFloat = 90

    var body: some View {
        ZStack {
            WindowHandle()
            find
            HStack(spacing: Space.small) {
                if !studio.isSolo {
                    logo
                    paths
                }
                Spacer()
                aside
            }
        }
        .padding(.leading, hasLights ? Self.lights : Space.medium)
        .padding(.trailing, Space.medium)
        .frame(height: Self.height)
    }

    private var logo: some View {
        Button {
            spin += 1
            studio.pick(.home)
        } label: {
            HStack(spacing: 7) {
                WaterLogo(height: 21, spin: spin)
                if studio.width > 900 { Text(verbatim: "plop").type(.head, .bold).foregroundStyle(Tone.strong) }
            }
            .padding(.trailing, Space.tight)
            .frame(height: 32)
            .contentShape(Rectangle())
        }
        .buttonStyle(.plain)
        .accessibilityLabel(say("홈"))
        .tip(say("홈"), Deed.home.sign)
    }

    private var paths: some View {
        GlassRow(gap: 6) {
            GlassButton(.listSide, say("목록 여닫기"), size: .small, keys: Deed.list.sign) { Hands(studio, plop).list() }
                .disabled(!Hands(studio, plop).canFlipList)
            GlassGroup {
                GlassButton(.back, say("뒤로"), size: .small, keys: Deed.back.sign) { studio.back() }.disabled(!studio.canGoBack)
                GlassButton(.next, say("앞으로"), size: .small, keys: Deed.forward.sign) { studio.forward() }.disabled(!studio.canGoAhead)
            }
        }
    }

    private var find: some View {
        Button { studio.isFinding = true } label: {
            HStack(spacing: 6) {
                Glyph(.search, 12, .medium)
                Text(say("찾기")).type(.sub)
                Spacer(minLength: Space.small)
                Keys(Deed.find.sign)
            }
            .foregroundStyle(Tone.muted)
            .padding(.horizontal, Space.medium)
            .frame(width: min(400, studio.width * 0.3), height: 30)
            .contentShape(Capsule())
            .glass(Capsule(), interactive: true)
        }
        .buttonStyle(.plain)
        .opacity(studio.isSolo ? 0 : 1)
        .disabled(studio.isSolo)
        .accessibilityHidden(studio.isSolo)
        // 신호등 자리만큼 밀린 것을 되돌려 창의 한가운데에 둔다
        .offset(x: hasLights ? (Space.medium - Self.lights) / 2 : 0)
    }

    private var aside: some View {
        GlassButton(.noteSide, say("살펴보기 여닫기"), size: .small, keys: Deed.aside.sign) { Hands(studio, plop).aside() }
            .disabled(!Hands(studio, plop).canFlipAside)
    }
}

/// 끌면 창이 움직이고, 두 번 누르면 시스템 설정에서 정한 대로 커진다.
struct WindowHandle: View {
    var body: some View {
        Color.clear
            .contentShape(Rectangle())
            .gesture(WindowDragGesture())
            .allowsWindowActivationEvents(true)
            .simultaneousGesture(TapGesture(count: 2).onEnded(grow))
            .accessibilityHidden(true)
    }

    private func grow() {
        let window = NSApp.currentEvent?.window ?? NSApp.keyWindow
        switch UserDefaults.standard.string(forKey: "AppleActionOnDoubleClick") {
        case "None": break
        case "Minimize": window?.performMiniaturize(nil)
        default: window?.performZoom(nil)
        }
    }
}
