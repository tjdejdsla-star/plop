import PlopData
import PlopDesign
import PlopStore
import SwiftUI

/// 좁은 자리의 설정 첫 화면: 찾기, 지금 보는 컴퓨터, 묶음들.
struct SettingsHome: View {
    @State private var text = ""
    @Environment(\.go) private var go
    @Environment(\.isTour) private var isTour

    var body: some View {
        Leaf(say("설정"), .plain, width: Extent.reading) {
            Column(width: Extent.reading) {
                SettingSearch(text: $text).padding(.top, pick(0, -Space.tight))
                if text.allSatisfy(\.isWhitespace) {
                    ComputerRow()
                    Troubles()
                    ForEach(SettingShelf.all, id: \.self) { shelf in
                        // 둘러보기에는 컴퓨터가 없다. 거기서 오는 설정은 고장처럼 보여서 뺀다
                        let places = shelf.places.filter { !isTour || [.settings(.look), .help].contains($0) }
                        if places.isEmpty {
                            SettingHint(say("알림, AI·계정, 권한, Mac 설정은 Mac을 연결하면 보여요.")).padding(.top, 2)
                        } else {
                            SettingGroup(shelf.name, icons: true) { ForEach(places, id: \.self) { ShelfRow(place: $0) } }
                        }
                    }
                } else {
                    SettingFinds(text: text)
                }
            }
            .scrollDismissesKeyboard(.immediately)
        }
    }
}

private struct SettingSearch: View {
    @Binding var text: String
    @FocusState private var isTyping: Bool

    var body: some View {
        HStack(spacing: 9) {
            Glyph(.search, 17).foregroundStyle(Tone.muted)
            TextField(text: $text, prompt: Text(say("설정 검색")).foregroundStyle(Tone.hint)) { Text(say("설정 검색")) }
                .textFieldStyle(.plain)
                .focused($isTyping)
                .submitLabel(.search)
                .autocorrectionDisabled()
                #if os(iOS)
                .textInputAutocapitalization(.never)
                #endif
            if !text.isEmpty {
                Button { text = "" } label: {
                    Image(systemName: "xmark.circle.fill").frame(width: 44, height: 44).contentShape(Rectangle())
                }
                .buttonStyle(.plain)
                .accessibilityLabel(say("검색 지우기"))
            }
        }
        .type(.body)
        .foregroundStyle(Tone.strong)
        .padding(.leading, 13)
        .frame(minHeight: 44)
        .background(Tone.fill, in: RoundedRectangle(cornerRadius: 13))
        .contentShape(Rectangle())
        .onTapGesture { isTyping = true }
    }
}

private struct ShelfRow: View {
    let place: Place
    @Environment(Plop.self) private var plop
    @Environment(\.go) private var go

    var body: some View {
        Row(place.settingTitle, place.settingIcon, note: note, opens: true, action: { go(place) })
    }

    private var note: String? { place == .settings(.mac) && plop.reach == .away ? say("닿지 않아요") : nil }
}

/// 지금 보고 있는 컴퓨터. 누르면 이어 둔 컴퓨터를 고르고 끊는다.
private struct ComputerRow: View {
    @Environment(Plop.self) private var plop
    @Environment(\.go) private var go
    @Environment(\.isTour) private var isTour

    var body: some View {
        Button { go(.settings(.phones, at: "/mine")) } label: {
            HStack(spacing: 14) {
                Glyph(isTour ? .person : plop.reach == .live ? .computer(plop.name) : .mac, 20, .medium).foregroundStyle(Tone.inverse)
                    .frame(width: 50, height: 50)
                    .background(Tone.strong, in: Circle())
                VStack(alignment: .leading, spacing: 5) {
                    Text(say("내 Mac")).type(18, .semibold).foregroundStyle(Tone.strong).lineLimit(1)
                    HStack(spacing: 6) {
                        dot
                        Text(line).type(.sub).foregroundStyle(Tone.muted).lineLimit(2)
                    }
                }
                .frame(maxWidth: .infinity, alignment: .leading)
                Glyph(.next, 13, .medium).foregroundStyle(Tone.faint)
            }
            .padding(.top, 20)
            .padding(.bottom, 2)
            .contentShape(Rectangle())
        }
        .buttonStyle(DimStyle())
        .accessibilityElement(children: .combine)
        .accessibilityHint(say("Mac 연결을 열어요"))
    }

    /// 이어져 있으면 채운 점, 아니면 빈 고리.
    private var dot: some View {
        Circle().strokeBorder(Tone.muted, lineWidth: 1.5).background(Circle().fill(plop.reach == .live ? Tone.muted : .clear))
            .frame(width: 6, height: 6).accessibilityHidden(true)
    }

    private var line: String {
        if isTour { return say("둘러보기 종료 · Mac 연결") }
        return switch plop.reach {
        case .live: plop.name
        case .joining: say("\(plop.name)에 연결하는 중")
        case .away: say("\(plop.name)에 닿지 않아요")
        case .unpaired: say("이은 컴퓨터가 없어요")
        }
    }
}

/// plop 이 먼저 알아챈 막힘. 없으면 자리도 없다.
struct Troubles: View {
    @Environment(Plop.self) private var plop

    var body: some View {
        if !plop.home.problems.isEmpty { SettingGroup { TroubleLines() } }
    }
}

struct TroubleLines: View {
    private static let side = pick(Space.row, Space.row + 2)
    @Environment(Plop.self) private var plop
    @Environment(\.dynamicTypeSize) private var textSize

    var body: some View {
        ForEach(plop.home.problems) { problem in
            HStack(spacing: 10) {
                if !Taste.isMac { Circle().fill(Tone.muted).frame(width: 6, height: 6).accessibilityHidden(true) }
                Text(problem.text).type(.row, pick(.medium, .regular), tight: true).foregroundStyle(pick(Tone.text, Tone.strong))
                    .lineLimit(textSize.isAccessibilitySize ? nil : 2)
                Spacer(minLength: 8)
                if let label = problem.fixLabel { GlassButton(label, size: .small) { plop.fix(problem: problem.id) } }
            }
            .padding(.horizontal, Self.side)
            .padding(.vertical, 2)
            .frame(minHeight: pick(41, 44))
            .rowLine(from: pick(0, Self.side), height: pick(1, 0.5))
        }
    }
}

/// 넓은 자리의 왼쪽 목록. 위아래 글쇠로도 옮겨 다닌다.
struct SettingsSide: View {
    let chosen: Place
    /// 설정이 떠 있는 창이면 닫는 것.
    let close: Leave?
    @State private var text = ""
    @Environment(\.go) private var go

    var body: some View {
        ScrollView {
            VStack(alignment: .leading, spacing: 0) {
                HStack {
                    Text(say("설정")).type(16, .semibold).foregroundStyle(Tone.text).padding(.leading, 12)
                    Spacer()
                    if let close { SheetTool(.close, 14, say("설정 닫기")) { close() } }
                }
                .frame(minHeight: 30)
                .padding(.bottom, 8)
                TextField(say("설정 찾기"), text: $text)
                    .textFieldStyle(.plain)
                    .type(.sub)
                    .padding(.horizontal, 11)
                    .frame(height: 32)
                    .background(Tone.chosen, in: RoundedRectangle(cornerRadius: 9, style: .continuous))
                    .onSubmit { if let first = SettingItem.find(text, in: SettingItem.all).first { go(first.place) } }
                    .padding(.bottom, 14)
                if text.allSatisfy(\.isWhitespace) { list } else { SettingFinds(text: text) }
            }
            .padding(.horizontal, 12)
        }
        .padding(.top, 18)
        .padding(.bottom, 12)
        .background(Tone.desk)
        .overlay(alignment: .trailing) { Tone.line.frame(width: 1) }
    }

    private var list: some View {
        VStack(alignment: .leading, spacing: 18) {
            ForEach(SettingShelf.all, id: \.self) { shelf in
                VStack(spacing: 2) {
                    ForEach(shelf.places, id: \.self) { place in SideRow(place: place, isChosen: place == chosen) { go(place) } }
                }
            }
        }
        .dropSelection(radius: 8, tone: Tone.text.opacity(0.075))
        .focusable()
        .focusEffectDisabled()
        .onKeyPress(.downArrow) { step(1) }
        .onKeyPress(.upArrow) { step(-1) }
    }

    private func step(_ by: Int) -> KeyPress.Result {
        let all = SettingShelf.all.flatMap(\.places)
        guard let now = all.firstIndex(of: chosen), all.indices.contains(now + by) else { return .ignored }
        go(all[now + by])
        return .handled
    }
}

/// 설정 창의 작은 그림 단추. 손을 올릴 때만 판이 보인다.
struct SheetTool: View {
    private let icon: Icon
    private let size: CGFloat
    private let words: String
    private let action: () -> Void
    @State private var isOver = false

    init(_ icon: Icon, _ size: CGFloat, _ words: String, action: @escaping () -> Void) {
        self.icon = icon
        self.size = size
        self.words = words
        self.action = action
    }

    var body: some View {
        Button(action: action) {
            Glyph(icon, size).foregroundStyle(isOver ? Tone.strong : Tone.muted)
                .frame(width: 30, height: 30)
                .background(isOver ? Tone.hover : .clear, in: RoundedRectangle(cornerRadius: 6, style: .continuous))
                .contentShape(Rectangle())
        }
        .buttonStyle(.plain)
        .onHover { isOver = $0 }
        .animation(Move.small, value: isOver)
        .help(words)
        .accessibilityLabel(words)
    }
}

/// 목록의 한 줄. 모두 맡겨 둔 동안에는 권한의 방패에 색이 든다.
private struct SideRow: View {
    let place: Place
    let isChosen: Bool
    let open: () -> Void
    @State private var isOver = false
    @Environment(Plop.self) private var plop

    var body: some View {
        let isFree = place == .settings(.permission) && plop.settings.permission.value?.level == .full
        Button(action: open) {
            HStack(spacing: 10) {
                Glyph(place.settingIcon, 13).foregroundStyle(isFree ? Tone.free : ink).frame(width: 18)
                Text(place.settingTitle).type(.row, isChosen ? .semibold : .medium).foregroundStyle(ink).lineLimit(1)
                Spacer(minLength: 6)
                if isFree { Text("Super").type(12).foregroundStyle(Tone.faint) }
            }
            .padding(.horizontal, 12)
            .frame(height: 33)
            .background(isOver && !isChosen ? Tone.hover : .clear, in: RoundedRectangle(cornerRadius: 8, style: .continuous))
            .contentShape(Rectangle())
        }
        .buttonStyle(.plain)
        .spot(isChosen)
        .onHover { isOver = $0 }
        .animation(.easeOut(duration: 0.12), value: isOver)
        .accessibilityAddTraits(isChosen ? .isSelected : [])
    }

    private var ink: Color { isChosen || isOver ? Tone.strong : Tone.muted }
}

/// 찾은 설정. 고르면 그 쪽의 그 줄로 간다.
private struct SettingFinds: View {
    let text: String
    @Environment(\.go) private var go
    @Environment(\.horizontalSizeClass) private var width

    var body: some View {
        let found = SettingItem.find(text, in: SettingItem.all)
        if found.isEmpty {
            Text(pick(say("찾은 것이 없어요"), say("검색 결과가 없어요."))).type(pick(.sub, .value)).foregroundStyle(pick(Tone.faint, Tone.muted))
                .frame(minHeight: pick(33, 0)).padding(.top, pick(0, 28)).padding(.horizontal, pick(12, 0))
        } else if width == .compact {
            SettingGroup(say("검색 결과"), icons: true) { rows(found) }
        } else {
            VStack(spacing: 2) { rows(found) }.denseRows()
        }
    }

    private func rows(_ found: [SettingItem]) -> some View {
        ForEach(found) { item in
            Row(item.title, item.place.settingIcon, sub: item.title == item.place.settingTitle ? nil : item.place.settingTitle, action: { go(item.place) })
        }
    }
}
