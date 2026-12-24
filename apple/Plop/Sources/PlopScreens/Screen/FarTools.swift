#if os(iOS)
import PlopDesign
import SwiftUI

/// 아래 막대 위에 펼치는 판. 한 번에 하나만.
enum FarPanel { case mouse, keys, guide }

/// 아래 막대: 왼쪽은 누르는 방법, 오른쪽은 마우스·글자판·특수 글쇠.
struct FarBar: View {
    let sight: Far.Sight
    let panel: FarPanel?
    let show: (FarPanel) -> Void
    @Namespace private var space
    @Environment(\.accessibilityReduceMotion) private var calm

    var body: some View {
        HStack(spacing: 12) {
            HStack(spacing: 0) {
                way(say("터치패드"), .pad)
                way(say("바로 누르기"), .direct)
            }
            .padding(4)
            .glass(Capsule())
            .layoutPriority(1)
            Spacer(minLength: 0)
            HStack(spacing: 0) {
                tool(.point, say("마우스"), panel == .mouse) { show(.mouse) }
                tool(.keyboard, say("키보드"), sight.isTyping) { sight.pad?.setTyping(!sight.isTyping) }
                tool(.command, say("특수 키"), panel == .keys) { show(.keys) }
            }
            .padding(4)
            .glass(Capsule())
        }
        .dynamicTypeSize(...DynamicTypeSize.large)
        .padding(.horizontal, 16)
        .padding(.top, 10)
        .padding(.bottom, 4)
        .animation(calm ? nil : .spring(response: 0.32, dampingFraction: 0.86), value: sight.way)
        .animation(calm ? nil : .spring(response: 0.32, dampingFraction: 0.86), value: panel)
    }

    private func way(_ words: String, _ way: Far.Sight.Way) -> some View {
        let isOn = sight.way == way
        return FarTap(words, isOn: isOn) {
            sight.way = way
            sight.tell(way == .pad ? say("밀면 커서가 움직이고, 톡 치면 눌려요") : say("톡 친 자리를 바로 눌러요. 밀면 스크롤돼요"), 2.6)
        } label: {
            Text(words).far(15, isOn ? .semibold : .medium)
                .lineLimit(1).fixedSize()
                .padding(.horizontal, 14).frame(height: 36)
                .background { if isOn { Capsule().fill(Tone.strong).matchedGeometryEffect(id: "way", in: space) } }
        }
        .buttonStyle(.plain)
    }

    private func tool(_ icon: Icon, _ words: String, _ isOn: Bool, _ act: @escaping () -> Void) -> some View {
        FarTap(words, isOn: isOn, act: act) {
            Glyph(icon, 16, .medium).frame(width: 46, height: 36).background { if isOn { Capsule().fill(Tone.strong) } }
        }
        .buttonStyle(.plain)
    }
}

struct FarPanelView: View {
    let panel: FarPanel
    let sight: Far.Sight
    let show: (FarPanel) -> Void
    let close: () -> Void

    var body: some View {
        Group {
            switch panel {
            case .mouse: mouse
            case .keys: keys
            case .guide: FarGuide(way: sight.way, close: close)
            }
        }
        .dynamicTypeSize(...DynamicTypeSize.xxLarge)
    }

    // MARK: 마우스

    private var mouse: some View {
        VStack(spacing: 8) {
            HStack(spacing: 8) {
                FarKey(say("오른쪽 누르기"), isOn: sight.arm == .right) { sight.pad?.right() }
                FarKey(say("두 번 누르기"), isOn: sight.arm == .double) { sight.pad?.double() }
                FarKey(say("끌기"), isOn: sight.arm == .drag) { sight.pad?.drag() }
            }
            ScrollPad(sight: sight)
            HStack(spacing: 8) {
                FarKey(icon: .minus, say("축소")) { sight.pad?.zoom(1 / 1.6) }
                FarKey(looking, words: say("보는 화면 바꾸기")) { sight.pad?.next() }
                FarKey(icon: .plus, say("확대")) { sight.pad?.zoom(1.6) }
                FarKey(say("손짓"), words: say("손짓 안내")) { show(.guide) }
            }
        }
    }

    private var looking: String {
        switch sight.look {
        case .whole: say("화면 전체")
        case .part(let at): say("화면 \(at + 1)")
        case .loose: say("다 보기")
        }
    }

    // MARK: 글자판에 없는 글쇠

    private var keys: some View {
        VStack(spacing: 8) {
            HStack(spacing: 8) {
                mod(.command, say("커맨드"))
                mod(.option, say("옵션"))
                mod(.control, say("컨트롤"))
                mod(.shift, say("시프트"))
                FarKey("esc") { sight.press(.escape, []) }
                FarKey("tab") { sight.press(.tab, []) }
            }
            HStack(spacing: 8) {
                FarKey("←", words: say("왼쪽")) { sight.press(.left, []) }
                FarKey("↑", words: say("위")) { sight.press(.up, []) }
                FarKey("↓", words: say("아래")) { sight.press(.down, []) }
                FarKey("→", words: say("오른쪽")) { sight.press(.right, []) }
                FarKey("⏎", words: say("엔터")) { sight.press(.enter, []) }
                FarKey("⌫", words: say("지우기")) { sight.press(.backspace, []) }
            }
            HStack(spacing: 8) {
                FarKey("space") { sight.strike([Far.Keys.space]) }
                FarKey(say("찾기"), words: say("Spotlight 열기")) { sight.strike([Far.Keys.space], [.command]) }
                FarKey(say("앱 바꾸기")) { sight.strike([Far.Keys.tab], [.command]) }
            }
        }
    }

    private func mod(_ mod: Far.Mod, _ words: String) -> some View { FarKey(mod.rawValue, words: words, isOn: sight.mods.contains(mod), isMod: true) { sight.hold(mod) } }
}

/// 판에 놓이는 네모난 글쇠.
private struct FarKey: View {
    private let title: String?
    private let icon: Icon?
    private let words: String
    private let isOn: Bool
    private let isMod: Bool
    private let act: () -> Void

    init(_ title: String, words: String? = nil, isOn: Bool = false, isMod: Bool = false, act: @escaping () -> Void) {
        (self.title, icon, self.words, self.isOn, self.isMod, self.act) = (title, nil, words ?? title, isOn, isMod, act)
    }

    init(icon: Icon, _ words: String, act: @escaping () -> Void) {
        (title, self.icon, self.words, isOn, isMod, self.act) = (nil, icon, words, false, false, act)
    }

    var body: some View {
        FarTap(words, isOn: isOn, act: act) {
            Group {
                if let title { Text(verbatim: title).far(isMod ? 16 : 15, isOn ? .semibold : .regular).lineLimit(1).minimumScaleFactor(0.8) }
                if let icon { Glyph(icon, 14, .semibold) }
            }
            .frame(maxWidth: .infinity, minHeight: 44)
            .background(isOn ? Tone.strong : Tone.fill, in: .rect(cornerRadius: 12, style: .continuous))
        }
        .buttonStyle(.plain)
    }
}

/// 밀어서 스크롤하는 판. 떼면 조금 더 미끄러진다.
private struct ScrollPad: View {
    let sight: Far.Sight
    @State private var last: CGSize?

    var body: some View {
        HStack(spacing: 8) {
            Glyph(.roam, 13, .medium)
            Text(say("여기를 밀어 스크롤")).far(15)
        }
        .foregroundStyle(last == nil ? Tone.faint : Tone.strong)
        .frame(maxWidth: .infinity, minHeight: 58)
        .background(last == nil ? Tone.fill : Tone.strong.opacity(0.14), in: .rect(cornerRadius: 12, style: .continuous))
        .contentShape(Rectangle())
        .holdsSwipe()
        .gesture(
            DragGesture(minimumDistance: 0)
                .onChanged { drag in
                    let from = last ?? .zero
                    last = drag.translation
                    sight.pad?.scroll(CGPoint(x: drag.translation.width - from.width, y: drag.translation.height - from.height))
                }
                .onEnded { drag in
                    last = nil
                    sight.pad?.coast(CGPoint(x: drag.velocity.width, y: drag.velocity.height))
                }
        )
        .accessibilityElement()
        .accessibilityLabel(say("스크롤 판"))
        .accessibilityAdjustableAction { way in sight.pad?.scroll(CGPoint(x: 0, y: way == .increment ? -66 : 66)) }
    }
}

/// 손짓 안내. 처음 이었을 때 한 번 펼치고, 마우스 판의 "손짓"으로 다시 본다.
private struct FarGuide: View {
    let way: Far.Sight.Way
    let close: () -> Void

    private var lines: [(String, String)] {
        let first = way == .pad
            ? [(say("한 손가락으로 밀기"), say("커서 움직이기")), (say("톡"), say("누르기"))]
            : [(say("톡"), say("그 자리 누르기")), (say("한 손가락으로 밀기"), say("스크롤 · 확대했을 땐 화면 옮기기"))]
        return first + [
            (say("두 손가락으로 밀기"), say("스크롤")), (say("두 손가락으로 톡"), say("오른쪽 누르기")), (say("길게 누른 채 밀기"), say("끌기")),
            (say("두 손가락 벌리기"), say("확대")),
        ]
    }

    var body: some View {
        VStack(alignment: .leading, spacing: 10) {
            HStack(alignment: .firstTextBaseline, spacing: 8) {
                Text(say("손짓")).far(16, .semibold).foregroundStyle(Tone.strong)
                Text(way == .pad ? say("터치패드") : say("바로 누르기")).far(14).foregroundStyle(Tone.faint)
            }
            LazyVGrid(columns: Array(repeating: GridItem(.flexible(), spacing: 12, alignment: .topLeading), count: 2), alignment: .leading, spacing: 9) {
                ForEach(lines, id: \.0) { line in
                    VStack(alignment: .leading, spacing: 1) {
                        Text(line.0).far(15, .medium).foregroundStyle(Tone.strong).lineLimit(1).minimumScaleFactor(0.85)
                        Text(line.1).far(14).foregroundStyle(Tone.faint).lineLimit(2)
                    }
                    .accessibilityElement(children: .combine)
                }
            }
            HStack {
                Text(say("마우스 버튼에도 같은 기능이 있어요")).far(14).foregroundStyle(Tone.faint)
                Spacer(minLength: 8)
                GlassButton(say("알겠어요"), nil, .main, size: .small, action: close)
            }
        }
        .padding(.bottom, 2)
    }
}
#endif
