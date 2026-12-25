import PlopData
import PlopDesign
import PlopStore
import SwiftUI

// 작성칸의 폴더, 권한, AI 단추가 여는 시스템 메뉴의 줄들.

/// 작업 폴더: 자동 찾기, 가까운 폴더 몇, 찾기.
struct FolderLines: View {
    let pen: Pen
    let near: [WorkFolder]
    let find: () -> Void
    let browse: () -> Void

    var body: some View {
        Section(say("작업 폴더")) {
            MenuPick(say("자동 찾기"), chosen: pen.folder == nil) { pen.folder = nil }
            if let mine = pen.folder, !near.contains(where: { $0.path == mine.path }) {
                MenuPick(mine.name, sub: mine.short ?? mine.path, chosen: true) {}
            }
            ForEach(near) { folder in
                MenuPick(folder.name, sub: folder.short, chosen: folder.path == pen.folder?.path) { pen.folder = folder }
            }
        }
        Section { Button(say("폴더 찾기"), systemImage: "magnifyingglass", action: find) }
        if isMac { Button(say("Finder에서 선택"), systemImage: "folder.badge.plus", action: browse) }
    }
}

/// 이번 말의 권한. 스레드나 프로젝트에 정해 둔 것은 바꾸지 않는다.
struct LevelLines: View {
    let pen: Pen
    let plop: Plop
    /// 따로 고르지 않았을 때의 단계.
    let base: Heritage

    var body: some View {
        Section(say("이번 요청")) {
            if pen.level != nil { MenuPick(say("기본값"), sub: base.title, chosen: false) { pen.level = nil } }
            ForEach([Level.basic, .manual, .auto, .full], id: \.self) { level in
                MenuPick(level.title, level.icon, sub: level.about, chosen: now == level) { choose(level) }
            }
        }
        Section { MenuPick(Level.read.title, chosen: now == .read) { choose(.read) } }
        #if os(macOS)
        Section { Button(say("Mac 접근 권한")) { DoorGuide.show(plop) } }
        #endif
    }

    private var now: Level? { pen.level ?? base.one }

    /// 가장 넓은 단계는 이 기기의 주인만 켤 수 있다.
    private func choose(_ level: Level) {
        guard level == .full, now != .full else { return pen.level = level }
        Task {
            if await Owner.confirm(say("이번 요청에 파일 수정·실행·설치 허용")) { pen.level = level } else { plop.remark(say("인증 취소")) }
        }
    }
}

extension Level {
    /// 작성칸에서 부르는 이름.
    var title: String { self == .read ? say("읽기 전용") : name }
}

/// 맡길 AI: 알아서, 켜 둔 AI 들.
struct SeatLines: View {
    let pen: Pen
    let engines: [PlopData.Engine]
    let chosen: (String) -> Void

    var body: some View {
        // Mac 은 묶음의 이름이 함께 보인다
        if isMac { picker.pickerStyle(.inline) } else { picker }
    }

    private var picker: some View {
        Picker(say("맡길 AI"), selection: Binding { pen.rivals.count > 1 ? "?" : pen.seat?.engine ?? "" } set: { chosen($0) }) {
            Text(say("알아서")).tag("")
            ForEach(engines) { Text($0.name).tag($0.id) }
        }
    }
}

/// 가까운 폴더 몇. 메뉴를 연 뒤에 물으면 빈 채로 떴다가 바뀌므로 미리 받아 둔다.
@Observable final class Nearby {
    private static let most = 6
    /// 이보다 묵으면 다시 묻는다(초).
    private static let old: TimeInterval = 60
    /// 빈 답은 닿지 못한 것일 수 있어 이만큼만 믿는다(초).
    private static let empty: TimeInterval = 5

    private(set) var folders: [WorkFolder] = []
    /// 일을 시작할 수 있는 곳. 자세히 볼 때만 받는다.
    private(set) var starts: [Start] = []
    /// 묻고 있거나 받은 답. 받기 전에 글을 쓰기 시작해 다시 불려도 하던 물음을 끊지 않고 이어 받는다.
    @ObservationIgnored private var ask: (spot: Spot, at: Date, answer: Task<[WorkFolder], Never>)?

    struct Spot: Hashable {
        var project: String?
        var thread: Int?
    }

    func know(_ spot: Spot, _ plop: Plop) async {
        if ask?.spot != spot { folders = [] }
        if ask?.spot != spot || (ask?.at.timeIntervalSinceNow ?? 0) < -Self.old {
            ask = (spot, .now, Task { await plop.folders("", project: spot.project, thread: spot.thread) })
            if plop.settings.depth == .pro { Task { starts = await plop.starts() } }
        }
        guard let ask else { return }
        let new = await ask.answer.value
        guard self.ask?.answer == ask.answer else { return }
        if new.isEmpty { self.ask?.at = min(ask.at, .now - Self.old + Self.empty) }
        folders = Array(new.prefix(Self.most))
    }
}
