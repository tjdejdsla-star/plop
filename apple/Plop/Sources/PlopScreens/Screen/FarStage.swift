#if os(iOS)
import PlopDesign
import PlopStore
import SwiftUI
import UIKit

/// 위의 이름 줄, Mac 화면, 그 아래의 단추들. 이어지기 앞과 끊긴 뒤에는 화면 자리에 그 형편을 보인다.
struct FarStage: View {
    @Bindable var sight: Far.Sight
    @State private var panel: FarPanel?
    @Environment(Plop.self) private var plop
    @Environment(\.leave) private var leave
    @Environment(\.accessibilityReduceMotion) private var calm

    private static let seen = "screen.gestures"

    private var isLive: Bool { sight.phase == .live }

    var body: some View {
        VStack(spacing: 0) {
            head
            ZStack {
                FarGlass(sight: sight)
                    .holdsSwipe()
                    .accessibilityHint(say("아래 단추로 오른쪽 누르기와 글자판을 쓸 수 있어요"))
                if !isLive { FarGate(sight: sight).background(Far.page) }
            }
            if isLive {
                if let panel { FarPanelView(panel: panel, sight: sight, show: show, close: seen).padding(.horizontal, 16).padding(.top, 12) }
                FarBar(sight: sight, panel: panel, show: show)
            }
        }
        .onChange(of: sight.phase) { _, now in
            if now != .live { return panel = panel == .keys ? nil : panel }
            if !UserDefaults.standard.bool(forKey: Self.seen) { panel = .guide }
        }
        .onChange(of: plop.work.macAsks.first?.id) { if Novel.screen.isIn, let ask = plop.work.macAsks.first { sight.show(ask) } }
    }

    private func show(_ new: FarPanel) {
        if panel == .guide { UserDefaults.standard.set(true, forKey: Self.seen) }
        withAnimation(calm ? nil : .easeOut(duration: 0.2)) { panel = panel == new ? nil : new }
    }

    private func seen() {
        UserDefaults.standard.set(true, forKey: Self.seen)
        withAnimation(calm ? nil : .easeOut(duration: 0.2)) { panel = nil }
    }

    private var head: some View {
        HStack(spacing: 4) {
            FarTap(say("뒤로")) { leave?() } label: { Glyph(.back, 19, .medium).frame(width: 44, height: 44) }
                .buttonStyle(PressStyle())
            Text(say("Mac 화면")).far(16, .semibold).foregroundStyle(Tone.strong).fixedSize().accessibilityAddTraits(.isHeader)
            Text(sight.hint ?? sight.making)
                .far(14).foregroundStyle(Tone.faint).lineLimit(1).padding(.leading, 8)
                .opacity(sight.hint == nil && sight.making.isEmpty ? 0 : 1)
                .animation(calm ? nil : .easeOut(duration: 0.2), value: sight.hint)
                .accessibilityAddTraits(.updatesFrequently)
            Spacer(minLength: 8)
            if isLive {
                if Novel.screen.isIn { more }
                FarTap(say("끊기")) { sight.quit() } label: { Glyph(.power, 15, .medium).frame(width: 40, height: 40) }.buttonStyle(.plain)
            }
        }
        .dynamicTypeSize(...DynamicTypeSize.xxLarge)
        .padding(.leading, 6)
        .padding(.trailing, 8)
        .frame(height: 48)
    }

    private var more: some View {
        Menu {
            if let ask = plop.work.macAsks.first { Button(say("허용 창 보기")) { sight.show(ask) } }
            Section {
                Button(say("폰의 글 붙여 넣기")) { sight.paste(UIPasteboard.general.string ?? "") }
                Button(say("Mac 에서 복사한 글 가져오기")) { sight.fetch() }
            }
            Picker(say("화질"), selection: $sight.quality) {
                Text(say("선명하게")).tag(Far.Quality.sharp)
                Text(say("느린 인터넷에 맞게")).tag(Far.Quality.light)
            }
            .pickerStyle(.inline)
        } label: { Glyph(.dots, 15, .medium).foregroundStyle(Tone.strong).frame(width: 40, height: 40).contentShape(Rectangle()) }
            .accessibilityLabel(say("더 보기"))
    }
}

extension View {
    /// 이 화면의 글씨. 설정한 글자 크기를 따라 1.3배까지만 자란다: 화면이 설 자리를 남겨야 한다.
    func far(_ size: CGFloat, _ weight: Font.Weight = .regular) -> some View { modifier(FarType(size: size, weight: weight)) }
}

private struct FarType: ViewModifier {
    let size: CGFloat
    let weight: Font.Weight
    @ScaledMetric(relativeTo: .body) private var one: CGFloat = 1

    func body(content: Content) -> some View {
        content.font(.system(size: size * min(one, 1.3), weight: weight)).tracking(size >= 16 && weight == .semibold ? -0.3 : 0)
    }
}

/// 누르면 톡 하고 울리는 단추 하나.
struct FarTap<Label: View>: View {
    private let words: String
    private let isOn: Bool
    private let act: () -> Void
    private let label: Label
    @State private var taps = 0

    init(_ words: String, isOn: Bool = false, act: @escaping () -> Void, @ViewBuilder label: () -> Label) {
        (self.words, self.isOn, self.act, self.label) = (words, isOn, act, label())
    }

    var body: some View {
        Button {
            taps += 1
            act()
        } label: { label.foregroundStyle(isOn ? Tone.inverse : Tone.strong).contentShape(Rectangle()) }
            .feel(taps)
            .accessibilityLabel(words)
            .accessibilityAddTraits(isOn ? .isSelected : [])
    }
}
#endif
