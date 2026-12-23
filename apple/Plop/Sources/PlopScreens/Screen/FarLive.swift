#if os(iOS)
import PlopDesign
import PlopStore
import SwiftUI
import UIKit

/// Mac 화면과 그 위의 단추들.
struct FarLive: View {
    @Bindable var sight: Far.Sight
    @State private var hasKeys = false
    @State private var shows = !UserDefaults.standard.bool(forKey: Self.seen)
    @State private var below: CGFloat = 0
    @State private var above: CGFloat = 0
    @Environment(Plop.self) private var plop
    @Environment(\.leave) private var leave
    @Environment(\.accessibilityReduceMotion) private var calm

    private static let seen = "screen.gestures"

    private var isAway: Bool { sight.phase != .live }
    private var pad: FarPad? { sight.glass as? FarPad }

    var body: some View {
        ZStack {
            Color.black
            FarGlass(sight: sight, above: above, below: below)
                .accessibilityHint(say("아래 단추로 오른쪽 누르기와 글자판을 쓸 수 있어요"))
            if isAway { FarWait(words: say("다시 잇는 중")).background(.black.opacity(0.5)).environment(\.colorScheme, .dark) }
        }
        .ignoresSafeArea()
        .overlay(alignment: .top) { top.onGeometryChange(for: CGFloat.self) { $0.frame(in: .global).maxY } action: { above = $0 } }
        .overlay(alignment: .bottom) { tools }
        .overlay { if shows { FarGestures(way: sight.way) { UserDefaults.standard.set(true, forKey: Self.seen); shows = false } } }
        .environment(\.colorScheme, .dark)
        .animation(calm ? nil : Move.small, value: hasKeys)
        .animation(calm ? nil : Move.small, value: shows)
        .animation(calm ? nil : Move.small, value: sight.hint)
        .statusBarHidden()
        .onChange(of: plop.work.macAsks.first?.id) { if let ask = plop.work.macAsks.first { sight.show(ask) } }
    }

    // MARK: 위

    private var top: some View {
        HStack(spacing: Space.small) {
            GlassButton(.close, say("화면 끊기")) {
                sight.leave(forgets: true)
                leave?()
            }
            Spacer(minLength: 0)
            if let words = sight.hint ?? (sight.making.isEmpty ? nil : sight.making) {
                Text(words).type(.sub, .medium).foregroundStyle(Tone.strong)
                    .padding(.horizontal, Space.large).padding(.vertical, 9)
                    .glass(.bubble)
                    .transition(.opacity)
                    .accessibilityAddTraits(.updatesFrequently)
            }
            Spacer(minLength: 0)
            Menu { more } label: { Glyph(.dots, 18, .medium).foregroundStyle(Tone.strong).frame(width: Extent.touch, height: Extent.touch).glass(Circle()).contentShape(Circle()) }
                .accessibilityLabel(say("더 보기"))
        }
        .padding(.horizontal, Extent.barSide)
        .padding(.vertical, Space.small)
    }

    @ViewBuilder private var more: some View {
        if let ask = plop.work.macAsks.first { Button(say("허용 창 보기")) { sight.show(ask) } }
        if sight.parts.count > 1 {
            Picker(say("모니터"), selection: $sight.part) {
                Text(say("모두")).tag(Int?.none)
                ForEach(sight.parts.indices, id: \.self) { Text(say("모니터 \($0 + 1)")).tag(Int?.some($0)) }
            }
            .pickerStyle(.inline)
        }
        Section {
            Button(say("폰의 글 붙여 넣기")) { sight.paste(UIPasteboard.general.string ?? "") }
            Button(say("Mac 에서 복사한 글 가져오기")) { sight.fetch() }
        }
        Section {
            Button(say("크게 보기")) { pad?.zoom(1.6) }
            Button(say("작게 보기")) { pad?.zoom(1 / 1.6) }
        }
        Picker(say("화질"), selection: $sight.quality) {
            Text(say("선명하게")).tag(Far.Quality.sharp)
            Text(say("느린 인터넷에 맞게")).tag(Far.Quality.light)
        }
        .pickerStyle(.inline)
        Button(say("손짓 보기")) { shows = true }
    }

    // MARK: 아래

    private var tools: some View {
        VStack(spacing: Space.small) {
            if hasKeys { FarKeys(sight: sight).transition(.opacity) }
            HStack(spacing: 0) {
                GlassGroup {
                    GlassButton(sight.way == .pad ? say("터치패드") : say("바로 누르기"), size: .small, action: swap)
                        .accessibilityHint(say("손가락으로 누르는 방법을 바꿔요"))
                }
                Spacer(minLength: Space.small)
                GlassGroup {
                    GlassButton(say("오른쪽"), size: .small) { pad?.rightClick() }.accessibilityLabel(say("오른쪽 누르기"))
                    GlassButton(say("두 번"), size: .small) { pad?.doubleClick() }.accessibilityLabel(say("두 번 누르기"))
                    GlassButton("⌘", size: .small) { hasKeys.toggle() }.accessibilityLabel(say("특수 글쇠")).accessibilityAddTraits(hasKeys ? .isSelected : [])
                    GlassButton(.keyboard, sight.isTyping ? say("글자판 내리기") : say("글자판 올리기"), size: .small, filled: sight.isTyping) { pad?.setTyping(!sight.isTyping) }
                }
            }
        }
        .padding(.horizontal, Extent.barSide)
        .padding(.bottom, Space.small)
        .disabled(isAway)
        .onGeometryChange(for: CGFloat.self) { space in
            // 글자판이 올라오면 화면도 그만큼 위로 물러난다
            max(0, UIScreen.main.bounds.height - space.frame(in: .global).minY)
        } action: { below = $0 }
    }

    private func swap() {
        sight.way = sight.way == .pad ? .direct : .pad
        sight.tell(sight.way == .pad ? say("밀면 커서가 움직이고 톡 치면 눌려요") : say("톡 친 자리를 바로 눌러요"))
    }
}

/// 글자판에 없는 글쇠. 꾸밈 글쇠는 눌러 두면 다음 글쇠 하나와 함께 간다.
private struct FarKeys: View {
    let sight: Far.Sight

    var body: some View {
        GlassPanel(radius: 24) {
            ScrollView(.horizontal) {
                HStack(spacing: 2) {
                    ForEach(Far.Mod.allCases, id: \.self) { mod in
                        key(mod.rawValue, name(mod), isOn: sight.mods.contains(mod)) { sight.mods.formSymmetricDifference([mod]) }
                    }
                    key("esc", nil) { sight.press(.escape, []) }
                    key("tab", nil) { sight.press(.tab, []) }
                    arrow(.back, say("왼쪽"), .left)
                    arrow(.bottom, say("아래"), .down)
                    arrow(.send, say("위"), .up)
                    arrow(.next, say("오른쪽"), .right)
                    key("⏎", say("엔터")) { sight.press(.enter, []) }
                    key("⌫", say("지우기")) { sight.press(.backspace, []) }
                    key("⌘Space", say("Spotlight")) { sight.strike([Far.Keys.space], [.command]) }
                    key("⌘Tab", say("앱 바꾸기")) { sight.strike([Far.Keys.tab], [.command]) }
                }
                .padding(.horizontal, 6)
            }
            .scrollIndicators(.hidden)
            .frame(height: 48)
        }
        .feel(sight.mods)
    }

    private func name(_ mod: Far.Mod) -> String {
        switch mod {
        case .command: "Command"
        case .option: "Option"
        case .control: "Control"
        case .shift: "Shift"
        }
    }

    private func key(_ title: String, _ words: String?, isOn: Bool = false, _ act: @escaping () -> Void) -> some View {
        Button(action: act) {
            Text(verbatim: title)
                .font(.system(size: 14, weight: .medium))
                .foregroundStyle(isOn ? Tone.inverse : Tone.strong)
                .frame(minWidth: 40, minHeight: 36)
                .padding(.horizontal, 4)
                .background(isOn ? Tone.strong : .clear, in: Capsule())
                .contentShape(Rectangle())
        }
        .buttonStyle(.plain)
        .accessibilityLabel(words ?? title)
        .accessibilityAddTraits(isOn ? .isSelected : [])
    }

    private func arrow(_ icon: Icon, _ words: String, _ key: Term.Key) -> some View {
        Button { sight.press(key, []) } label: { Glyph(icon, 14, .medium).foregroundStyle(Tone.strong).frame(width: 38, height: 36).contentShape(Rectangle()) }
            .buttonStyle(.plain)
            .buttonRepeatBehavior(.enabled)
            .accessibilityLabel(words)
    }
}

/// 손짓 안내. 처음 열었을 때 한 번 뜨고, 더 보기에서 다시 본다.
private struct FarGestures: View {
    let way: Far.Sight.Way
    let close: () -> Void

    private var lines: [(String, String)] {
        let both = [
            (say("두 손가락으로 톡"), say("오른쪽 누르기")), (say("두 손가락으로 밀기"), say("구르기")), (say("두 손가락 벌리기"), say("크게 보기")),
            (say("길게 누른 채 밀기"), say("끌기")),
        ]
        return way == .pad
            ? [(say("한 손가락으로 밀기"), say("커서 움직이기")), (say("톡"), say("누르기"))] + both
            : [(say("톡"), say("그 자리 누르기")), (say("한 손가락으로 밀기"), say("구르기, 크게 볼 때는 화면 옮기기"))] + both
    }

    var body: some View {
        ZStack {
            Color.black.opacity(0.4).ignoresSafeArea().onTapGesture(perform: close).accessibilityHidden(true)
            VStack(alignment: .leading, spacing: Space.large) {
                Text(way == .pad ? say("터치패드처럼 써요") : say("보이는 곳을 바로 눌러요")).type(.head).foregroundStyle(Tone.strong)
                Grid(alignment: .leadingFirstTextBaseline, horizontalSpacing: Space.large, verticalSpacing: Space.medium) {
                    ForEach(lines, id: \.0) { line in
                        GridRow {
                            Text(line.0).type(.sub).foregroundStyle(Tone.muted)
                            Text(line.1).type(.sub, .medium).foregroundStyle(Tone.strong)
                        }
                        .accessibilityElement(children: .combine)
                    }
                }
                GlassButton(say("알겠어요"), nil, .main, wide: true, action: close)
            }
            .padding(Space.wide)
            .frame(maxWidth: 380)
            .glass(RoundedRectangle(cornerRadius: Round.large, style: .continuous))
            .padding(Space.wide)
            .accessibilityAddTraits(.isModal)
        }
        .transition(.opacity)
    }
}
#endif
