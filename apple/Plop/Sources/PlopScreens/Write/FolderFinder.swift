import PlopData
import PlopDesign
import PlopStore
import SwiftUI

/// Mac 의 폴더를 찾아 고르는 판. 함께 읽을 참고 폴더를 더하거나, 부르는 이름으로 그 자리를 기억해 둘 수 있다.
struct FolderFinder: View {
    let pen: Pen
    let plop: Plop
    let spot: Nearby.Spot
    let close: () -> Void
    @State private var words = ""
    @State private var found: FolderSearch?
    @State private var refs: [WorkFolder] = []
    @State private var fault: String?
    @State private var isAsking = false
    @State private var isSaving = false
    /// 고르면 그 자리를 이름으로 기억한다.
    @State private var keeps = false
    @State private var showsHome = false
    /// 다시 찾기를 누른 횟수.
    @State private var turn = 0
    @State private var tall: CGFloat = 200
    @Environment(\.accessibilityReduceMotion) private var calm
    @Environment(\.scenePhase) private var phase

    static let hit: CGFloat = pick(32, 44)

    var body: some View {
        VStack(spacing: 0) {
            FinderHead(
                words: $words, isBusy: isAsking || isSaving, isEdited: pen.folder != nil && refs != kept, search: { turn += 1 }, done: { pen.folder.map(take) }, close: close
            ) { options }
            Hairline().padding(.horizontal, 12)
            ScrollView {
                list.padding(4).onGeometryChange(for: CGFloat.self, of: { $0.size.height.rounded(.up) }) { new in
                    // 찾는 동안 비었다 차며 판이 출렁이지 않게 다 온 뒤에 맞춘다
                    if !isAsking, found != nil || fault != nil { withAnimation(calm ? nil : .smooth(duration: 0.18)) { tall = new + Self.hit + 7 } }
                }
            }
            .scrollBounceBehavior(.basedOnSize)
            .scrollDismissesKeyboard(.never)
        }
        .frame(height: isMac ? nil : min(348, max(128, tall)))
        .type(15)
        .foregroundStyle(Tone.strong)
        .buttonStyle(.plain)
        .disabled(isSaving)
        .onAppear { refs = kept }
        // 다른 앱에 다녀오면 닫혀 있다
        .onChange(of: phase) { if !isMac, phase == .background { close() } }
        .task(id: "\(words)·\(turn)") { await search() }
    }

    private var kept: [WorkFolder] { pen.folder?.refs ?? [] }

    // MARK: 줄

    private var list: some View {
        VStack(alignment: .leading, spacing: 0) {
            if showsHome, let found {
                if let home = found.home { place("plop", home) }
                if let outputs = found.outputs { place(say("결과물"), outputs) }
                Hairline().padding(.vertical, 5)
            }
            if let mine = pen.folder { chosen(mine) }
            if words.isEmpty { auto }
            if let fault {
                note(fault)
            } else if let found, !isAsking {
                if found.folders.isEmpty { note(found.isDenied ? say("Mac 폴더 접근 권한 필요") : found.isKept ? say("기억한 폴더의 위치를 확인하세요") : say("폴더 없음")) }
                ForEach(found.folders) { folder in
                    FinderRow(
                        folder: folder, isMain: folder.path == pen.folder?.path, isRef: refs.contains { $0.path == folder.path },
                        canRef: pen.folder != nil && refs.count < WorkFolder.mostRefs, pick: { take(folder) }, ref: { flip(folder) })
                }
                if found.hasMore { note(say("검색 결과 더 있음 · 이름 또는 경로로 검색")) }
            }
        }
    }

    @ViewBuilder private func chosen(_ mine: WorkFolder) -> some View {
        place(say("작업"), mine.path)
        ForEach(refs) { ref in
            HStack(spacing: 0) {
                place(say("참고"), ref.path)
                Button { flip(ref) } label: {
                    Image(systemName: "minus.circle").frame(width: Self.hit, height: Self.hit).contentShape(Rectangle())
                }
                .accessibilityLabel(say("\(ref.name) 참고 폴더 빼기"))
            }
        }
        Hairline().padding(.top, 4)
    }

    private var auto: some View {
        Button {
            pen.folder = nil
            close()
        } label: {
            HStack(spacing: 11) {
                Image(systemName: "scope").font(.system(size: 17)).foregroundStyle(Tone.muted).frame(width: 22)
                Text(say("자동 찾기")).type(15, .medium)
                Spacer(minLength: 0)
                if pen.folder == nil { Glyph(.check, 15, .semibold) }
            }
            .padding(.horizontal, 13)
            .frame(minHeight: Self.hit)
            .contentShape(Rectangle())
        }
        .accessibilityAddTraits(pen.folder == nil ? .isSelected : [])
    }

    private func place(_ name: String, _ path: String) -> some View {
        HStack(spacing: 8) {
            Text(name).type(12, .medium).foregroundStyle(Tone.faint)
            Text(path).type(13).lineLimit(2).truncationMode(.middle).textSelection(.enabled)
            Spacer(minLength: 0)
        }
        .padding(.horizontal, 13)
        .padding(.vertical, 7)
    }

    private func note(_ words: String) -> some View { Text(words).type(13).foregroundStyle(Tone.faint).padding(13) }

    // MARK: 더 있는 것

    private var options: some View {
        Menu {
            if isMac { FinderDoor { words = $0; turn += 1 } }
            Button(say("다시 찾기"), systemImage: "arrow.clockwise") { turn += 1 }
            Toggle(say("plop 저장 위치"), systemImage: "internaldrive", isOn: $showsHome)
            Toggle(found?.alias.map { say("‘\($0)’ 위치 기억") } ?? say("선택한 폴더 기억"), systemImage: "pin", isOn: $keeps).disabled(isAsking)
            if let alias = found?.alias, found?.isKept == true {
                Button(say("‘\(alias)’ 연결 해제"), systemImage: "pin.slash") {
                    Task { if await remember(nil, as: alias) { turn += 1 } }
                }
            }
            #if os(macOS)
            FinderAccess(plop: plop, close: close)
            #endif
        } label: {
            Image(systemName: keeps ? "pin.fill" : "ellipsis").font(.system(size: 16, weight: .semibold)).frame(width: Self.hit, height: Self.hit).contentShape(Rectangle())
        }
        .bareMenu()
        .accessibilityLabel(say("폴더 옵션"))
    }

    // MARK: 하는 일

    private func flip(_ folder: WorkFolder) {
        if refs.contains(where: { $0.path == folder.path }) { refs.removeAll { $0.path == folder.path } } else { refs.append(folder) }
    }

    private func take(_ folder: WorkFolder) {
        var mine = folder
        let others = refs.filter { $0.path != folder.path }
        mine.refs = others.isEmpty ? nil : others
        Task {
            if keeps, !(await remember(mine, as: found?.alias ?? mine.name)) { return }
            pen.folder = mine
            close()
        }
    }

    private func remember(_ folder: WorkFolder?, as alias: String) async -> Bool {
        isSaving = true
        defer { isSaving = false }
        do throws(Fault) {
            try await plop.remember(folder: folder, as: alias)
            keeps = false
            return true
        } catch {
            fault = error.line
            return false
        }
    }

    private func search() async {
        (fault, keeps, isAsking) = (nil, false, true)
        if !words.isEmpty { try? await Task.sleep(for: .milliseconds(200)) }
        guard !Task.isCancelled else { return }
        let new = await plop.search(folder: words, said: pen.text, project: spot.project, thread: spot.thread, again: turn > 0)
        guard !Task.isCancelled else { return }
        isAsking = false
        if let new { found = new } else { fault = say("Mac 연결 실패") }
    }
}

/// 찾는 칸과 단추 둘. 참고 폴더를 바꿨으면 닫기 대신 완료.
private struct FinderHead<Options: View>: View {
    @Binding var words: String
    let isBusy: Bool
    let isEdited: Bool
    let search: () -> Void
    let done: () -> Void
    let close: () -> Void
    @ViewBuilder let options: Options
    private let hit = FolderFinder.hit

    var body: some View {
        HStack(spacing: 0) {
            Glyph(.search, 16, .medium).foregroundStyle(Tone.faint).padding(.trailing, 9)
            field.textFieldStyle(.plain).type(15).autocorrectionDisabled().onSubmit(search)
            if isBusy {
                ProgressView().controlSize(.small).frame(width: hit)
            } else if !words.isEmpty {
                Button { words = "" } label: {
                    Image(systemName: "xmark.circle.fill").foregroundStyle(Tone.faint).frame(width: hit, height: hit).contentShape(Rectangle())
                }
                .accessibilityLabel(say("검색어 지우기"))
            }
            options
            if isEdited {
                Button(action: done) { Text(say("완료")).type(15, .semibold).frame(minWidth: hit, minHeight: hit).contentShape(Rectangle()) }
            } else {
                Button(action: close) { Glyph(.close, 14, .medium).frame(width: hit, height: hit).contentShape(Rectangle()) }.accessibilityLabel(say("닫기"))
            }
        }
        .padding(.leading, 17)
        .padding(.trailing, 6)
        .frame(minHeight: hit + 6)
    }

    private var field: some View {
        let field = TextField(text: $words, prompt: Text(say("Mac 폴더 검색")).foregroundStyle(Tone.hint)) { Text(say("Mac 폴더 검색")) }
        #if os(iOS)
        return field.textInputAutocapitalization(.never).submitLabel(.search)
        #else
        return field
        #endif
    }
}

/// 찾은 폴더 하나. 이미 고른 것이 있으면 참고로 더할 수 있다.
private struct FinderRow: View {
    let folder: WorkFolder
    let isMain: Bool
    let isRef: Bool
    let canRef: Bool
    let pick: () -> Void
    let ref: () -> Void

    var body: some View {
        HStack(spacing: 0) {
            Button(action: pick) { face }
                .accessibilityValue(folder.path)
                .accessibilityAddTraits(isMain ? .isSelected : [])
            if !isMain, isRef || canRef {
                Button(action: ref) {
                    HStack(spacing: 3) {
                        Glyph(isRef ? .check : .plus, 12, .medium)
                        Text(say("참고")).type(12, .medium)
                    }
                    .foregroundStyle(isRef ? Tone.strong : Tone.muted)
                    .frame(minWidth: 51, minHeight: FolderFinder.hit)
                    .contentShape(Rectangle())
                }
                .accessibilityLabel(isRef ? say("\(folder.name) 참고 폴더 빼기") : say("\(folder.name) 참고 폴더 추가"))
            }
        }
        .padding(.trailing, 5)
    }

    private var face: some View {
        HStack(spacing: 11) {
            Image(systemName: isMain ? "folder.fill" : "folder").font(.system(size: 17)).foregroundStyle(Tone.muted).frame(width: 22)
            VStack(alignment: .leading, spacing: 3) {
                HStack(spacing: 8) {
                    Text(folder.name).type(15, .medium).lineLimit(1).truncationMode(.middle).layoutPriority(1)
                    if let kind = folder.kind { Text(kind).type(12).foregroundStyle(Tone.faint).lineLimit(1) }
                }
                Text(folder.short ?? folder.path).type(12.5).foregroundStyle(Tone.muted).lineLimit(2).truncationMode(.middle)
            }
            Spacer(minLength: 0)
            if isMain { Glyph(.check, 15, .semibold).padding(.trailing, 8) }
        }
        .multilineTextAlignment(.leading)
        .padding(EdgeInsets(top: 9, leading: 13, bottom: 9, trailing: 5))
        .contentShape(Rectangle())
    }
}

/// Finder 에서 고르기(Mac). 메뉴는 고르면 사라지므로 창은 앱이 띄운다.
private struct FinderDoor: View {
    let picked: (String) -> Void

    var body: some View {
        #if os(macOS)
        Button(say("Finder에서 선택…"), systemImage: "folder.badge.plus") { chooseFolder(picked) }
        #endif
    }
}

#if os(macOS)
private struct FinderAccess: View {
    let plop: Plop
    let close: () -> Void

    var body: some View {
        Divider()
        Button(say("Mac 접근 권한"), systemImage: "lock") {
            close()
            DoorGuide.show(plop)
        }
    }
}
#endif

/// Finder 에서 이번 말의 폴더를 고른다. 본체가 일해도 된다고 하는 폴더만 된다.
func browseFolder(for pen: Pen, _ plop: Plop, _ spot: Nearby.Spot) {
    #if os(macOS)
    chooseFolder { path in
        Task {
            let found = await plop.folders(path, project: spot.project, thread: spot.thread)
            if let mine = found.first(where: { $0.path == path }) { pen.folder = mine } else { plop.remark(say("이 폴더는 고를 수 없어요")) }
        }
    }
    #endif
}

#if os(macOS)
/// 폴더 하나를 고르는 창. 고른 길을 준다.
func chooseFolder(_ picked: @escaping (String) -> Void) {
    let panel = NSOpenPanel()
    panel.canChooseDirectories = true
    panel.canChooseFiles = false
    panel.prompt = say("선택")
    panel.begin { reply in if reply == .OK, let path = panel.url?.path(percentEncoded: false) { picked(path.count > 1 && path.hasSuffix("/") ? String(path.dropLast()) : path) } }
}
#endif

private extension View {
    /// 그림만 보이는 메뉴 단추.
    @ViewBuilder func bareMenu() -> some View {
        #if os(macOS)
        menuStyle(.borderlessButton).menuIndicator(.hidden).fixedSize()
        #else
        self
        #endif
    }
}
