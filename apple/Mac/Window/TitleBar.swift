import AppKit
import PlopDesign
import PlopScreens
import PlopStore
import PlopWater
import SwiftUI

/// 창 위의 한 줄: 로고, 온 길, 보고 있는 프로젝트, 가운데 찾기, 칸 여닫기. 빈 데를 끌면 창이 따라온다.
struct TitleBar: View {
    let studio: Studio
    /// 창의 신호등 단추가 있나. 전체 화면에서는 숨는다.
    let hasLights: Bool
    @State private var spin = 0
    @AppStorage(LateWork.key) private var hasLate = false
    @AppStorage(Taste.Key.manner) private var manner = Taste.Manner.detail
    @Environment(Plop.self) private var plop
    @Environment(\.apart) private var apart

    static let height: CGFloat = 48
    /// 신호등 단추가 차지하는 자리.
    private static let lights: CGFloat = 68

    var body: some View {
        ZStack {
            WindowHandle()
            HStack(spacing: 3) {
                if hasLights { Color.clear.frame(width: Self.lights, height: 1) }
                if !studio.isSolo { lead }
                Spacer(minLength: 6)
                tail
            }
            .padding(.leading, 8)
            .padding(.trailing, 13)
            if !studio.isSolo { find }
        }
        .frame(height: Self.height)
    }

    // MARK: 왼쪽

    @ViewBuilder private var lead: some View {
        Button {
            spin += 1
            studio.pick(.home)
        } label: {
            HStack(spacing: 0) {
                WaterLogo(height: 20, spin: spin)
                Image("Wordmark").resizable().scaledToFit().frame(height: 20).foregroundStyle(Tone.strong)
            }
            .frame(height: 32)
            .contentShape(Rectangle())
        }
        .buttonStyle(.plain)
        .accessibilityLabel(say("홈"))
        .tip(say("홈"), Deed.home.sign)
        .padding(.trailing, 10)
        DeskButton(.back, say("뒤로"), size: 12, side: 27, keys: Deed.back.sign) { studio.back() }.disabled(!studio.canGoBack)
        DeskButton(.next, say("앞으로"), size: 12, side: 27, keys: Deed.forward.sign) { studio.forward() }.disabled(!studio.canGoAhead)
        if studio.isAtDesk, studio.width > 1050 {
            projects.frame(maxWidth: min(studio.width * 0.13, 190), alignment: .leading).padding(.leading, 8)
        }
    }

    private var projects: some View {
        DeskMenu(say("프로젝트 고르기")) {
            [
                (plop.projects.cards.value ?? []).map { card in MenuItem(card.name) { studio.go(.room(card.name)) } },
                [MenuItem(say("새 프로젝트")) { studio.over = .project }],
            ]
        } face: {
            HStack(spacing: 7) {
                Text(studio.project(plop) ?? say("작업실")).lineLimit(1)
                Glyph(.down, 9)
            }
            .type(13)
            .padding(.horizontal, 7)
            .frame(height: 29)
        }
    }

    // MARK: 가운데

    private var find: some View {
        Button { studio.over = .find } label: {
            HStack(spacing: 9) {
                Glyph(.search, 13)
                Text(say("찾기")).type(13).lineLimit(1)
                Spacer(minLength: 0)
                Text(verbatim: "⌘ K").type(11)
            }
            .foregroundStyle(Tone.faint)
            .padding(.horizontal, 12)
            .frame(width: min(440, max(180, min(studio.width * 0.32, studio.width - 600))), height: 32)
            .background(Tone.chosen, in: RoundedRectangle(cornerRadius: 10, style: .continuous))
            .contentShape(Rectangle())
        }
        .buttonStyle(.plain)
        .accessibilityLabel(say("찾기"))
    }

    // MARK: 오른쪽

    @ViewBuilder private var tail: some View {
        let fit = Fit(studio), hands = Hands(studio, plop)
        if studio.isSolo, let id = studio.thread { ThreadDots(id) }
        if studio.isAtDesk {
            if studio.scene.menu == .bench, !studio.isSolo {
                DeskButton(fit.hasList ? .listOpen : .listSide, fit.hasList ? say("목록 접기") : say("목록 펼치기"), keys: Deed.list.sign) { hands.list() }
                if manner == .detail { DeskButton(hasLate ? .floorOpen : .floorSide, hasLate ? say("활동 접기") : say("활동 펼치기")) { hasLate.toggle() } }
            }
            DeskButton(fit.hasSide ? .noteOpen : .noteSide, fit.hasSide ? say("검토 창 접기") : say("검토 창 펼치기"), keys: "⌘\\") { hands.aside() }
                .disabled(!hands.canFlipAside)
            Rectangle().fill(Tone.edge).frame(width: 1, height: 16).padding(.horizontal, 6)
        }
        if !studio.isSolo {
            WindowLook(studio: studio)
            if let id = studio.thread, let apart { DeskButton(.open, say("이 스레드를 새 창에서 열기"), keys: Deed.apart.sign) { apart(.thread(id)) } }
        }
    }
}

/// 화면 구성: 칸과 너비, 밝기, 안내.
private struct WindowLook: View {
    let studio: Studio
    @AppStorage(Taste.Key.light) private var light = Taste.Light.system
    @AppStorage(Floor.listKey) private var list = Double(Fit.usualList)
    @AppStorage(Floor.shareKey) private var share = Fit.usualShare

    var body: some View {
        DeskMenu(.filter, say("화면 구성")) {
            [
                [
                    MenuItem(studio.isQuiet ? say("나란히 보기") : say("대화에 집중")) { studio.flipQuiet() },
                    MenuItem(say("기본 너비로 되돌리기")) { (list, share) = (Double(Fit.usualList), Fit.usualShare) },
                ],
                Taste.Light.allCases.map { kind in MenuItem(kind.name, chosen: light == kind) { light = kind } },
                [
                    MenuItem(say("모든 스레드 보기")) { studio.openAll() },
                    MenuItem(say("단축키와 상태 안내")) { studio.over = .keys },
                ],
            ]
        }
        .fixedSize()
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
