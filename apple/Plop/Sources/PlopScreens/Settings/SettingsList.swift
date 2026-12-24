import PlopData
import PlopDesign
import PlopStore
import SwiftUI

/// 좁은 자리의 설정 첫 화면: 찾기, 지금 보는 컴퓨터, 묶음들.
struct SettingsHome: View {
    @State private var text = ""
    @Environment(\.go) private var go

    var body: some View {
        Leaf(say("설정"), .plain, width: Extent.reading) {
            Column(width: Extent.reading) {
                Field($text, say("설정 검색"), .search).padding(.top, pick(0, -Space.tight))
                if text.allSatisfy(\.isWhitespace) {
                    ComputerRow()
                    Troubles()
                    ForEach(SettingShelf.all, id: \.self) { shelf in
                        SettingGroup(shelf.name, icons: true) { ForEach(shelf.places, id: \.self) { ShelfRow(place: $0) } }
                    }
                } else {
                    SettingFinds(text: text)
                }
            }
            .scrollDismissesKeyboard(.immediately)
        }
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

    var body: some View {
        Button { go(.settings(.phones, at: "/mine")) } label: {
            HStack(spacing: 14) {
                Glyph(.mac, 20, .medium).foregroundStyle(Tone.inverse)
                    .frame(width: 50, height: 50)
                    .background(Tone.strong, in: Circle())
                VStack(alignment: .leading, spacing: 5) {
                    Text(say("내 Mac")).type(.action).foregroundStyle(Tone.strong)
                    HStack(spacing: 6) {
                        dot
                        Text(line).type(.sub).foregroundStyle(Tone.muted).lineLimit(1)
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
    }

    /// 이어져 있으면 채운 점, 아니면 빈 고리.
    private var dot: some View {
        Circle().strokeBorder(Tone.muted, lineWidth: 1.5).background(Circle().fill(plop.reach == .live ? Tone.muted : .clear))
            .frame(width: 6, height: 6).accessibilityHidden(true)
    }

    private var line: String {
        switch plop.reach {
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
        if !plop.home.problems.isEmpty {
            SettingGroup {
                ForEach(plop.home.problems) { problem in
                    HStack(spacing: 10) {
                        Circle().fill(Tone.muted).frame(width: 6, height: 6).accessibilityHidden(true)
                        Text(problem.text).type(pick(.row, .value)).foregroundStyle(Tone.strong).lineLimit(2)
                            .frame(maxWidth: .infinity, alignment: .leading)
                        if let label = problem.fixLabel { GlassButton(label, size: .small) { plop.fix(problem: problem.id) } }
                    }
                    .padding(.horizontal, Space.row)
                    .padding(.vertical, 2)
                    .frame(minHeight: 44)
                }
            }
        }
    }
}

/// 넓은 자리의 왼쪽 목록. 위아래 글쇠로도 옮겨 다닌다.
struct SettingsSide: View {
    let chosen: Place
    @State private var text = ""
    @Environment(\.go) private var go

    var body: some View {
        ScrollView {
            VStack(alignment: .leading, spacing: Space.medium) {
                Field($text, say("설정 찾기"), .search) { if let first = SettingItem.find(text, in: SettingItem.all).first { go(first.place) } }
                if text.allSatisfy(\.isWhitespace) { list } else { SettingFinds(text: text) }
            }
            .padding(Space.medium)
        }
        .topBar(on: Tone.side) { HeadBar(say("설정")) }
        .denseRows()
    }

    private var list: some View {
        VStack(alignment: .leading, spacing: Space.medium) {
            ForEach(SettingShelf.all, id: \.self) { shelf in
                VStack(spacing: 1) {
                    ForEach(shelf.places, id: \.self) { place in
                        Row(place.settingTitle, place.settingIcon, chosen: place == chosen) { go(place) }
                    }
                }
            }
        }
        .dropSelection(radius: 9)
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

/// 찾은 설정. 고르면 그 쪽의 그 줄로 간다.
private struct SettingFinds: View {
    let text: String
    @Environment(\.go) private var go
    @Environment(\.horizontalSizeClass) private var width

    var body: some View {
        let found = SettingItem.find(text, in: SettingItem.all)
        if found.isEmpty {
            Text(say("검색 결과가 없어요.")).type(.value).foregroundStyle(Tone.muted).padding(.top, pick(0, 28)).padding(.horizontal, pick(Space.small, 0))
        } else if width == .compact {
            SettingGroup(say("검색 결과"), icons: true) { rows(found) }
        } else {
            VStack(spacing: 1) { rows(found) }
        }
    }

    private func rows(_ found: [SettingItem]) -> some View {
        ForEach(found) { item in
            Row(item.title, item.place.settingIcon, sub: item.title == item.place.settingTitle ? nil : item.place.settingTitle, action: { go(item.place) })
        }
    }
}
