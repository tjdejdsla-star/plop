#if os(macOS)
import PlopData
import PlopDesign
import PlopStore
import PlopText
import SwiftUI

/// Mac 의 살펴보기 칸에서 보는 바뀐 것: 위에 파일 목록, 가운데에 고른 파일의 줄, 아래에 얼마나 보았는지.
/// 줄을 누르면 그 줄을 인용해 요청할 수 있게 쓰는 칸에 넣는다. 되돌리기와 메모까지 하는 온 화면은 `ChangesView` 다.
struct ChangesDesk: View {
    let job: Int
    @Environment(Plop.self) private var plop
    @Environment(\.go) private var go
    @Environment(\.jot) private var jot
    @State private var patch: Patch?
    @State private var spot = 0

    var body: some View {
        let changes = plop.work.changes(job: job)
        Group {
            if let patch, !patch.files.isEmpty {
                sheet(patch, isOld: changes.fault != nil)
            } else if changes.value != nil {
                let thread = plop.work.page(job: job).value?.thread
                DeskEmpty(say("변경 파일 없음"), .file, thread == nil ? nil : say("파일 보기")) { if let thread { go(.folder("", in: "thread:\(thread)")) } }
            } else if changes.fault != nil {
                DeskEmpty(say("변경 기록 로드 실패"), .noteSide, say("다시 불러오기")) { Task { await changes.reload() } }
            } else {
                PlopDesign.Mark.running.frame(maxWidth: .infinity, maxHeight: .infinity)
            }
        }
        .task(id: changes.value) { if let now = changes.value { await read(now) } }
        .watching(changes)
        .watching(plop.work.page(job: job))
        .watching(plop.work.branches(job: job))
    }

    /// 다시 불러와도 보던 파일에 머문다.
    private func read(_ now: PlopData.Changes) async {
        let old = patch.flatMap { $0.files.indices.contains(spot) ? $0.files[spot].path : nil }
        let new = await Patch.read(now)
        patch = new
        spot = new.files.firstIndex { $0.path == old } ?? 0
    }

    private func sheet(_ patch: Patch, isOld: Bool) -> some View {
        let file = patch.files[min(spot, patch.files.count - 1)]
        return VStack(spacing: 0) {
            ScrollView {
                LazyVStack(spacing: 0) {
                    ForEach(Array(patch.files.enumerated()), id: \.element.id) { place, one in
                        Button { spot = place } label: { FileLine(file: one, isSeen: Looked.shared.has(one.mark, job: job)) }
                            .buttonStyle(DeskStyle(chosen: place == spot))
                    }
                }
                .padding(8)
            }
            .frame(height: min(160, CGFloat(patch.files.count * 33 + 16)))
            head(file, isOld)
            if file.isCut || isOld {
                Text(isOld ? say("새로고침 실패 · 이전 변경 사항") : say("큰 파일 · 일부만 표시")).type(12).foregroundStyle(Tone.muted).padding(8)
            }
            FileBody(job: job, file: file) { line in ask(file, line) }
                .frame(maxWidth: .infinity, maxHeight: .infinity, alignment: .topLeading)
                .id(file.id)
            foot(patch)
        }
        .type(13)
        .foregroundStyle(Tone.text)
        .background(Tone.inset)
    }

    private func head(_ file: Patch.File, _ isOld: Bool) -> some View {
        HStack(spacing: 7) {
            Text(file.path).type(13, .medium).lineLimit(1).truncationMode(.middle)
            Spacer(minLength: 0)
            if !file.isCut, !file.hunks.isEmpty, !isOld {
                let isSeen = Looked.shared.has(file.mark, job: job)
                Button { Looked.shared.set(file.mark, job: job, !isSeen) } label: {
                    Label(isSeen ? say("확인함") : say("파일 확인"), systemImage: isSeen ? "checkmark.circle.fill" : "checkmark").padding(7)
                }
                .buttonStyle(DeskStyle(chosen: isSeen, ink: Tone.text))
            }
            DeskButton(.talk, say("파일에 수정 요청"), size: 13) { ask(file, nil) }
            if Novel.review.isIn { FileTools(job: job, file: file, canUndo: !(plop.work.branches(job: job).value ?? []).isEmpty) }
        }
        .padding(.horizontal, 15)
        .deskHead(41)
        .background(Tone.side)
    }

    private func foot(_ patch: Patch) -> some View {
        HStack {
            Text(say("확인한 파일 \(Looked.shared.count(job: job, of: patch.files.map(\.mark))) / \(patch.files.count)")).monospacedDigit()
            Spacer()
            if Novel.review.isIn { Button(say("모두 보기")) { go(.changes(job)) } }
            Button(say("다음 파일")) { spot = (spot + 1) % max(1, patch.files.count) }.disabled(patch.files.count < 2)
        }
        .buttonStyle(DeskStyle())
        .type(12.5)
        .foregroundStyle(Tone.muted)
        .padding(.horizontal, 18)
        .frame(height: 42)
        .background(Tone.side)
    }

    /// 어느 파일의 몇째 줄인지 쓰는 칸에 적어 준다. 무엇을 바꿀지는 사람이 이어 쓴다.
    private func ask(_ file: Patch.File, _ line: Patch.Line?) {
        var words = say("작업 #\(job)") + " · \(file.path)"
        if let line, let number = line.new ?? line.old {
            words += " · " + (line.new == nil ? say("수정 전 \(number)행") : say("\(number)행")) + "\n> " + line.text.prefix(240)
        }
        jot(words + "\n", about: plop.work.page(job: job).value?.thread)
    }
}

private struct FileLine: View {
    let file: Patch.File
    let isSeen: Bool

    var body: some View {
        HStack(spacing: 6) {
            Image(systemName: isSeen ? "checkmark.circle.fill" : "doc").font(.system(size: 11))
            Text(file.path).lineLimit(1).truncationMode(.middle)
            Spacer(minLength: 2)
            Text(verbatim: "+\(file.added)").monospacedDigit()
            Text(verbatim: "−\(file.removed)").monospacedDigit().foregroundStyle(Tone.faint)
        }
        .type(12.5)
        .foregroundStyle(Tone.muted)
        .padding(.horizontal, 11)
        .frame(height: 33)
        .contentShape(Rectangle())
        .help(file.path)
        .accessibilityValue(isSeen ? say("확인함") : "")
    }
}

/// 고른 파일 하나: 줄, 그림의 앞뒤, 또는 줄로 견줄 수 없다는 말.
private struct FileBody: View {
    let job: Int
    let file: Patch.File
    let choose: (Patch.Line) -> Void
    @Environment(Plop.self) private var plop

    var body: some View {
        if file.kind == .picture {
            HStack(alignment: .top, spacing: 12) { side(true, say("수정 전")); side(false, say("수정 후")) }
                .padding(18)
        } else if file.hunks.isEmpty {
            DeskEmpty(file.say ?? say("줄별 비교 없음"), .file)
        } else {
            ScrollView([.horizontal, .vertical]) {
                LazyVStack(alignment: .leading, spacing: 0) {
                    ForEach(rows) { row in
                        switch row.what {
                        case .line(let line): button(line)
                        case .head(let words): Text(verbatim: words).foregroundStyle(Tone.faint).padding(9)
                        }
                    }
                }
                .font(.system(size: 12, design: .monospaced))
            }
        }
    }

    private struct Line: Identifiable {
        enum What { case head(String), line(Patch.Line) }
        let id: Int
        let what: What
    }

    private var rows: [Line] {
        var out: [Line] = []
        for hunk in file.hunks {
            out.append(Line(id: out.count, what: .head(hunk.mark)))
            for line in hunk.lines { out.append(Line(id: out.count, what: .line(line))) }
        }
        return out
    }

    private func button(_ line: Patch.Line) -> some View {
        Button { choose(line) } label: {
            HStack(alignment: .firstTextBaseline, spacing: 7) {
                number(line.old)
                number(line.new)
                Text(verbatim: sign(line) + line.text).fixedSize().padding(.vertical, 4)
                Spacer(minLength: 10)
            }
            .padding(.leading, 9)
            .background(line.kind == .added ? Color.green.opacity(0.14) : line.kind == .removed ? Color.red.opacity(0.13) : .clear)
            .clipShape(RoundedRectangle(cornerRadius: 8, style: .continuous))
        }
        .buttonStyle(DeskStyle(ink: Tone.text))
        .help(say("이 줄을 인용해 요청하기"))
    }

    private func sign(_ line: Patch.Line) -> String { line.kind == .added ? "+" : line.kind == .removed ? "-" : " " }

    private func number(_ number: Int?) -> some View {
        Text(verbatim: number.map(String.init) ?? "").font(.system(size: 11, design: .monospaced)).foregroundStyle(Tone.faint).frame(width: 34, alignment: .trailing)
    }

    private func side(_ isBefore: Bool, _ words: String) -> some View {
        VStack(spacing: 8) {
            Text(words).type(12.5).foregroundStyle(Tone.muted)
            SidePicture(media: plop.picture(job: job, site: file.site, path: file.path, isBefore: isBefore), words: words).frame(maxWidth: .infinity, maxHeight: .infinity)
        }
    }
}

/// 고치기 앞이나 뒤의 그림. 새로 생긴 그림에는 앞의 것이 없어 깨진 그림 표시가 남는다.
private struct SidePicture: View {
    let media: Media?
    let words: String
    @State private var picture: CGImage?
    @State private var isMissing = false
    @Environment(\.photos) private var photos

    var body: some View {
        Group {
            if let picture {
                Image(decorative: picture, scale: 1).resizable().scaledToFit().accessibilityLabel(words)
            } else if isMissing {
                Glyph(.torn, 13).accessibilityLabel(say("이미지 열기 실패"))
            } else {
                Mark.running
            }
        }
        .task(id: media) {
            isMissing = false
            picture = if let media { await photos.image(media.path, pixels: 2048) } else { nil }
            isMissing = picture == nil && !Task.isCancelled
        }
    }
}

/// 칸이 비었을 때: 그림 하나, 한 줄, 갈 곳.
public struct DeskEmpty: View {
    private let words: String
    private let icon: Icon
    private let act: String?
    private let action: () -> Void

    public init(_ words: String, _ icon: Icon, _ act: String? = nil, action: @escaping () -> Void = {}) {
        self.words = words
        self.icon = icon
        self.act = act
        self.action = action
    }

    public var body: some View {
        VStack(spacing: 15) {
            Glyph(icon, 24, .light).foregroundStyle(Tone.muted)
            Text(words).type(14, .semibold).foregroundStyle(Tone.text).multilineTextAlignment(.center)
            if let act { DeskPill(act, action: action) }
        }
        .padding(24)
        .frame(maxWidth: .infinity, maxHeight: .infinity)
        .background(Tone.inset)
    }
}

private extension Patch.Hunk {
    /// git 이 적는 그대로: 어느 줄부터 몇 줄이 어떻게 바뀌었나.
    var mark: String {
        func span(_ from: Int, _ gone: Patch.Line.Kind) -> String {
            let count = lines.count { $0.kind != gone }
            return count == 1 ? "\(from)" : "\(from),\(count)"
        }
        return (["@@ -\(span(old, .added)) +\(span(new, .removed)) @@"] + [heading].compactMap { $0 }).joined(separator: " ")
    }
}

extension Patch.File {
    /// 어느 파일을 보았는지 적어 둘 때의 이름.
    var mark: String { "\(site ?? ""):\(path)" }
}
#endif
