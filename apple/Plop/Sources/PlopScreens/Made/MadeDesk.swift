#if os(macOS)
import PlopData
import PlopDesign
import PlopStore
import SwiftUI

/// Mac 의 만든 것 목록: 첫 모습이나 갈래의 그림, 이름, 프로젝트와 날. 고른 것은 오른쪽에서 크게 본다.
public struct MadeDesk: View {
    private let project: String?
    private let openWall: () -> Void
    @State private var part = MadePart.all
    @State private var word = ""
    @State private var isFinding = false
    @State private var isTyping = false
    @State private var all: [MadeItem] = []
    @State private var shown: [MadeItem] = []
    /// 앞의 것을 가져오는 중.
    @State private var isTurning = false
    @Environment(Plop.self) private var plop

    /// `openWall` 은 모두를 그림으로 펼쳐 보는 화면을 연다.
    public init(in project: String? = nil, openWall: @escaping () -> Void) {
        self.project = project
        self.openWall = openWall
    }

    public var body: some View {
        VStack(spacing: 0) {
            DeskListHead(project ?? say("만든 것")) {
                if !all.isEmpty { DeskMenu(.dots, say("더 보기")) { menu } }
            }
            if isFinding { find }
            ScrollView {
                LazyVStack(alignment: .leading, spacing: 0) {
                    if part != .all { DeskCap(part.name) }
                    ForEach(shown) { MadeDeskRow(item: $0, names: project == nil) }
                    none
                    older
                }
                .padding(.bottom, 24)
            }
        }
        .padding(.leading, 4)
        .onChange(of: plop.work.outcomes, initial: true) { fill() }
        .onChange(of: plop.work.older) { fill() }
        // 요즘 결과에 만든 것이 적으면 앞의 것으로 첫 화면을 채운다
        .task(id: plop.work.outcomes.isEmpty) { await turn(until: { all.count >= 12 }) }
        .onChange(of: part) { sift() }
        .onChange(of: word) { sift() }
        .picks(among: shown.map(\.place))
    }

    private var menu: [[MenuItem]] {
        let parts = MadePart.allCases.filter { part in part == .all || all.contains { part.holds($0.show.kind) } }
        return [
            [
                MenuItem(say("찾기"), .search) { (isFinding, isTyping) = (true, true) },
                MenuItem(say("그림으로 보기"), .grid, action: openWall),
            ],
            parts.count > 2 ? parts.map { one in MenuItem(one.name, chosen: one == part) { part = one } } : [],
        ]
    }

    private var find: some View {
        HStack(spacing: 4) {
            Field($word, say("이름이나 프로젝트로 찾기"), .search, focus: $isTyping)
            DeskButton(.close, say("닫기"), size: 11, side: 27) { (word, isFinding, isTyping) = ("", false, false) }
        }
        .padding(.horizontal, 6)
        .padding(.bottom, 2)
    }

    @ViewBuilder private var none: some View {
        if all.isEmpty {
            if !isTurning, plop.reach != .joining || !plop.work.outcomes.isEmpty { DeskNone(say("아직 만든 것이 없어요")) }
        } else if shown.isEmpty {
            DeskNone(word.isEmpty ? say("여기에는 아직 없어요") : say("“\(word)”에 맞는 것이 없어요"))
        }
    }

    /// 본체는 요즘 결과 서른 개만 보내 준다. 그보다 앞의 것은 누를 때 가져온다.
    @ViewBuilder private var older: some View {
        if plop.work.hasOlder, !all.isEmpty {
            DeskOption(isTurning ? say("가져오는 중") : say("더 오래된 것"), .history) {
                let now = shown.count
                Task { await turn(until: { shown.count > now }) }
            }
            .disabled(isTurning)
            .padding(.top, 14)
        }
    }

    /// 바라는 만큼 보일 때까지 앞으로 넘긴다. 만든 것이 드물어도 한 번에 스무 묶음까지만 본다.
    private func turn(until isEnough: () -> Bool) async {
        guard !isTurning, plop.work.hasOlder, !isEnough() else { return }
        isTurning = true
        defer { isTurning = false }
        for _ in 0..<20 where plop.work.hasOlder && !isEnough() && !Task.isCancelled {
            guard await plop.turnBack() else { return }
            fill()
        }
    }

    private func fill() {
        all = MadeItem.all(plop.work.outcomes + plop.work.older, in: project)
        sift()
    }

    private func sift() {
        let sift = Sift(word)
        shown = all.filter { item in part.holds(item.show.kind) && (sift?.finds(Sift.Hay(item.name, item.outcome.title, item.outcome.project)) ?? true) }
    }
}

extension MadeItem {
    /// 고르면 그 일의 결과. 일이 없는 것은 파일 그대로.
    var place: Place { outcome.job.map { .result($0) } ?? .show(show) }
}

private struct MadeDeskRow: View {
    let item: MadeItem
    let names: Bool
    @State private var isLost = false
    @Environment(\.go) private var go
    @Environment(\.here) private var here

    var body: some View {
        Button { go(item.place) } label: {
            HStack(spacing: 11) {
                face
                VStack(alignment: .leading, spacing: 2) {
                    Text(item.outcome.title).type(14, .medium)
                    Text(under).type(13).foregroundStyle(Tone.faint)
                }
                .lineLimit(1)
                Spacer(minLength: 0)
            }
            .padding(.horizontal, 10)
            .frame(height: 56)
        }
        .buttonStyle(DeskStyle(chosen: here == item.place, radius: 12, ink: Tone.text))
        .accessibilityAddTraits(here == item.place ? .isSelected : [])
        .modifier(MadeMenu(item: item))
    }

    private var under: String { [names ? item.outcome.project : nil, item.outcome.at.map { Moment.date($0) }].compactMap(\.self).joined(separator: " · ") }

    private var hasFile: Bool { item.outcome.file != nil }

    /// 글은 작게 줄이면 모두 같아 보여서 종류의 그림으로 둔다. 파일이 없는 일도 글이다.
    @ViewBuilder private var face: some View {
        let shape = RoundedRectangle(cornerRadius: 9, style: .continuous)
        if hasFile, item.outcome.thumb != nil, item.show.kind != .doc, !isLost, let picture = Poster.address(item.show, wide: false) {
            Photo(picture, width: 38, height: 38, radius: 9) { isLost = true }
        } else {
            Glyph(hasFile ? item.show.kind.icon(item.show.title) : .text, 14).foregroundStyle(Tone.muted).frame(width: 38, height: 38).background(Tone.hover, in: shape)
        }
    }
}
#endif
