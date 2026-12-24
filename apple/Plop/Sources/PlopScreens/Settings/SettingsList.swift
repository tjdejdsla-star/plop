import PlopDesign
import PlopStore
import SwiftUI

/// 좁은 자리의 설정 첫 화면: 찾기, 나, 묶음들.
struct SettingsHome: View {
    @State private var text = ""
    @Environment(\.go) private var go

    var body: some View {
        Leaf(say("설정"), .plain, width: Extent.reading) {
            Column(width: Extent.reading, gap: Space.group) {
                Field($text, say("설정 찾기"), .search)
                if text.allSatisfy(\.isWhitespace) {
                    Rows { MeRow() }
                    ForEach(Place.settingGroups, id: \.self) { places in
                        Rows(icons: true) {
                            ForEach(places, id: \.self) { place in
                                Row(place.settingTitle, place.settingIcon, opens: true, action: { go(place) })
                            }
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
            MeRow(chosen: chosen == .settings(.me))
            ForEach(Place.settingGroups, id: \.self) { places in
                VStack(spacing: 1) {
                    ForEach(places, id: \.self) { place in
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
        let all = [Place.settings(.me)] + Place.settingGroups.flatMap(\.self)
        guard let now = all.firstIndex(of: chosen), all.indices.contains(now + by) else { return .ignored }
        go(all[now + by])
        return .handled
    }
}

/// 맨 위의 나. 이름과, 지금 보고 있는 컴퓨터가 이어져 있는지.
private struct MeRow: View {
    var chosen = false
    @Environment(Plop.self) private var plop
    @Environment(\.go) private var go
    @Environment(\.horizontalSizeClass) private var width

    var body: some View {
        Row(say("나"), sub: line, chosen: chosen, opens: width == .compact, action: { go(.settings(.me)) }) {
            RowIcon(.person, chosen: chosen)
        } tail: {
            EmptyView()
        }
    }

    private var line: String {
        switch plop.reach {
        case .live: say("\(plop.name)에 연결됨")
        case .joining: say("\(plop.name)에 연결하는 중")
        case .away: say("\(plop.name)에 닿지 않아요")
        case .unpaired: say("이은 컴퓨터가 없어요")
        }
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
            Blank(say("찾은 설정이 없어요"), .search)
        } else if width == .compact {
            Rows(icons: true) { rows(found) }
        } else {
            VStack(spacing: 1) { rows(found) }
        }
    }

    private func rows(_ found: [SettingItem]) -> some View {
        ForEach(found) { item in
            Row(item.title, item.place.settingIcon, sub: item.place.settingTitle, action: { go(item.place) })
        }
    }
}
