import PlopData
import PlopDesign
import PlopStore
import SwiftUI

/// 작업 폴더. 고르지 않으면 plop 이 말을 보고 찾는다.
struct FolderButton: View {
    let pen: Pen
    let plop: Plop
    let spot: Nearby.Spot
    let near: Nearby
    /// 폴더를 찾는 판이 떠 있나.
    @Binding var open: Bool
    /// 아이폰의 판은 이 단추 자리에서 방울로 맺힌다. 화면 좌표.
    @Binding var seed: CGRect

    var body: some View {
        ComposerMenu(say("작업 폴더"), value: pen.folder?.name ?? pick(say("자동 찾기"), say("자동")), detail: pen.folder?.path) {
            FolderLines(pen: pen, near: near.folders) { open = true } browse: { browseFolder(for: pen, plop, spot) }
        } face: {
            Glyph(.folder, pick(15, 12), .medium, filled: pen.folder != nil).foregroundStyle(Tone.faint)
        }
        #if os(macOS)
        .popover(isPresented: $open, arrowEdge: .bottom) {
            FolderFinder(pen: pen, plop: plop, spot: spot) { open = false }.frame(width: 370, height: 375)
        }
        #else
        .onGeometryChange(for: CGRect.self, of: { $0.frame(in: .global) }) { seed = $0 }
        #endif
    }
}

/// 권한. 이번 말에 따로 정했을 때만 이름이 보인다.
struct LevelButton: View {
    let pen: Pen
    let plop: Plop
    let thread: Int?
    let project: String?
    /// 이름까지 놓을 자리가 있나.
    let isRoomy: Bool

    var body: some View {
        ComposerMenu(say("권한 방식"), value: words) {
            LevelLines(pen: pen, plop: plop, base: base)
        } face: {
            HStack(spacing: 5) {
                Glyph(.shield, pick(16, 18)).foregroundStyle((pen.level ?? base) == .full ? Tone.free : Tone.muted)
                if let level = pen.level, isRoomy { Text(level.title).type(.sub, .medium).foregroundStyle(Tone.text).lineLimit(1).fixedSize() }
            }
            .padding(.horizontal, pick(6, pen.level != nil && isRoomy ? 9 : 0))
        }
    }

    private var base: Level { plop.settings.permission.value?.level(thread: thread, project: project, engine: pen.seat?.engine) ?? .basic }

    private var words: String { "\((pen.level ?? base).title) · \(pen.level == nil ? say("기본값") : say("이번 요청만"))" }
}

/// 어디로 보낼 말인지(Mac). 첫 화면은 프로젝트를 메뉴에서 고르고, 스레드와 방은 보낼 곳을 고르는 창을 연다.
/// 폰에서는 화면이 곧 보낼 곳이라 없다.
struct AimButton: View {
    let pen: Pen
    let plop: Plop
    let project: String?
    let most: CGFloat
    @Environment(\.go) private var go

    var body: some View {
        if pen.target.picksProject {
            ComposerMenu(say("보낼 프로젝트"), value: pen.project ?? say("자동")) {
                Picker(say("보낼 프로젝트"), selection: Bindable(pen).project) {
                    Text(say("자동")).tag(String?.none)
                    ForEach(plop.projects.cards.value ?? []) { Text($0.name).tag($0.name as String?) }
                }
                .pickerStyle(.inline)
            } face: {
                face(pen.project ?? sayOne("프로젝트"))
            }
        } else if let project, let words {
            ComposerTool("\(say("보낼 곳")), \(words)") { go(.room(project, .hand)) } face: { face(words) }.help(say("보낼 곳과 스레드별 요청"))
        }
    }

    private func face(_ words: String) -> some View {
        HStack(spacing: 5) {
            Text(words).type(.sub).lineLimit(1).frame(maxWidth: most, alignment: .leading).fixedSize(horizontal: true, vertical: false).padding(.trailing, 4)
            Glyph(.down, 9)
        }
        .foregroundStyle(Tone.muted)
        .padding(.horizontal, 7)
    }

    private var words: String? {
        switch pen.target {
        case .thread: say("이 스레드")
        case .room: say("프로젝트 전체")
        case .home, .new, .job, .memo: nil
        }
    }
}

extension Target {
    var hint: String {
        switch self {
        case .home, .new: say("메시지 입력")
        case .thread: say("답장")
        case .room(let name): say("\(name)에 메시지")
        case .job: say("결과에 답장")
        case .memo: say("생각 덧붙이기")
        }
    }

    /// 프로젝트를 고를 수 있는 말인가. 다른 것은 놓인 자리가 곧 프로젝트다.
    var picksProject: Bool {
        switch self {
        case .home, .new: true
        default: false
        }
    }
}
