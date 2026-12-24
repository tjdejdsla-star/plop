import PlopData
import PlopDesign
import PlopStore
import SwiftUI

/// 프로젝트 방. 아이폰은 대화가 바탕이고 나머지는 한 겹 들어간다(`RoomPhone`, `RoomSide`).
/// Mac 은 머리의 갈래를 고르고, 아래 쓰는 칸은 바로 이 프로젝트에 맡긴다(`RoomDesk`).
public struct RoomView: View {
    #if os(iOS)
    private let side: Place.Part?
    #endif
    @State private var name: String
    /// 프로젝트 목록이 새것이라, 거기 없으면 정말 없다.
    @State private var isSure = false
    @Environment(Plop.self) private var plop
    @Environment(\.go) private var go

    public init(_ name: String, at part: Place.Part? = nil) {
        _name = State(initialValue: name)
        #if os(iOS)
        side = part
        #endif
    }

    public var body: some View {
        face
            .task { await plop.projects.cards.watch() }
            .task { await plop.threads.bench.watch() }
            .task {
                await plop.projects.cards.settle()
                isSure = true
            }
    }

    #if os(macOS)
    private var face: some View { RoomDesk(name: name, isGone: isGone, rename: rename) }
    #else
    @ViewBuilder private var face: some View {
        if isGone { Leaf(sayOne("프로젝트"), .plain) { gone } } else if let side { RoomSide(name: name, part: side, rename: rename) } else { RoomPhone(name: name, rename: rename) }
    }

    private var gone: some View {
        Blank(say("“\(name)” 프로젝트가 없어요"), .folder, sub: say("지웠거나 이름이 바뀌었을 수 있어요")) {
            GlassButton(say("프로젝트 모두 보기")) { go(.projects) }
        }
    }
    #endif

    /// 지웠거나 이름이 바뀐 프로젝트. 아직 불러오는 중이면 없는 것으로 보지 않는다.
    private var isGone: Bool { isSure && plop.projects.cards.value?.contains { $0.name == name } == false }

    private func rename(_ new: String) {
        let new = new.trimmingCharacters(in: .whitespacesAndNewlines)
        guard !new.isEmpty, new != name else { return }
        plop.rename(project: name, to: new)
        name = new
    }
}

/// 방의 파일. 묶인 폴더가 없으면 묶으러 가게 한다.
struct RoomFiles: View {
    let name: String
    let bind: () -> Void
    @Environment(Plop.self) private var plop

    var body: some View {
        Loaded(plop.projects.bounds(name)) { bounds in
            if bounds.items.isEmpty {
                Blank(say("묶인 폴더가 없어요"), .folder, sub: say("폴더를 묶으면 여기서 파일을 보고 고치고, AI 도 그 폴더에서 일해요")) {
                    GlassButton(say("폴더 묶기"), .plus, .main, action: bind)
                }
                .frame(maxHeight: .infinity, alignment: .top)
            } else {
                FileTree(root: Root.project(name).text)
            }
        }
    }
}
