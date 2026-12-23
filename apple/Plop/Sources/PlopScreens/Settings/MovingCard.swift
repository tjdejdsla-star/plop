import PlopData
import PlopDesign
import PlopStore
import SwiftUI
import UniformTypeIdentifiers

/// 옛 plop 에서 가져오기: 찾고, 무엇이 오는지 보이고, 누르면 가져온다. 이 Mac 앞에서만 쓴다(본체가 폰의 부탁은 받지 않는다).
/// 다시 켜는 단추는 `\.macHand` 의 `restart` 가 있을 때만 나온다.
///
///     MovingCard()                              // 설정
///     MovingCard(shown: { found in … }) { … }   // 첫 실행: 옛 plop 이 있는지 듣고, 다 끝나면 다음으로
public struct MovingCard: View {
    private enum Step: Equatable {
        case looking
        case missing(String?)
        case seen(Moving)
        case busy(Moving)
        case done(Moving)
    }

    private let shown: (Bool) -> Void
    private let ended: () -> Void
    @State private var move = API.Move()
    @State private var step = Step.looking
    @State private var fault: String?
    @State private var asksOver = false
    @State private var picks: Folder?
    @Environment(Plop.self) private var plop

    /// `shown` 은 옛 plop 을 찾았는지, `ended` 는 가져오고 다시 켜기까지 끝났을 때.
    public init(shown: @escaping (Bool) -> Void = { _ in }, ended: @escaping () -> Void = {}) {
        self.shown = shown
        self.ended = ended
    }

    public var body: some View {
        Card {
            VStack(alignment: .leading, spacing: Space.medium) {
                switch step {
                case .looking: MovingWait(say("옛 plop 을 찾는 중"))
                case .missing(let why): missing(why)
                case .seen(let found): seen(found)
                case .busy(let found): MovingWait(say("가져오는 중"), found.brief ?? say("기록이 많으면 몇 분 걸려요"))
                case .done(let moved): MovingEnd(moved: moved, folder: move.folder, ended: ended)
                }
            }
            .frame(maxWidth: .infinity, alignment: .leading)
        }
        .task { if step == .looking { await look(isFirst: true) } }
        .fileImporter(isPresented: Binding { picks != nil } set: { if !$0 { picks = nil } }, allowedContentTypes: [.folder]) { [picks] result in
            if case .success(let folder) = result { chose(folder, as: picks ?? .old) }
        }
        .fileDialogDefaultDirectory(picks == .work ? .homeDirectory : .applicationSupportDirectory)
        .fileDialogBrowserOptions(.includeHiddenFiles)
    }

    private enum Folder { case old, work }

    // MARK: 장면

    /// 처음 열었을 때는 찾지 못한 것이 아니라 없는 것일 수 있다.
    @ViewBuilder private func missing(_ why: String?) -> some View {
        if let why {
            MovingWords(say("옛 plop 을 찾지 못했어요"), why)
        } else {
            MovingWords(say("쓰던 plop 이 따로 있나요?"), say("그 plop 이 자료를 두던 폴더를 알려 주세요. plop.db 가 들어 있어요."))
        }
        MovingButtons { GlassButton(say("자료 폴더 고르기"), .folder, size: .small) { picks = .old } }
    }

    @ViewBuilder private func seen(_ found: Moving) -> some View {
        MovingWords(say("옛 plop 을 찾았어요"), found.brief)
        if let until = found.until {
            Hint(say("\(until.formatted(.dateTime.month().day().hour().minute()))까지의 기록이에요. 옛 plop 의 자료는 그대로 남아요."))
        }
        if found.isOldAwake { Hint(say("옛 plop 이 켜져 있어요. 지금까지 적힌 것만 와요."), .info) }
        if let backup = found.backup { Hint(say("옛 기록이 깨져 있어 \(backup.formatted(.dateTime.month().day()))의 백업에서 읽어요."), .info) }
        MovingDetail(found: found)
        if found.needsWork {
            HStack(spacing: Space.medium) {
                Hint(say("지난 결과를 둔 작업 폴더를 찾지 못했어요. 골라 주면 결과도 열려요."), .info).frame(maxWidth: .infinity, alignment: .leading)
                GlassButton(say("작업 폴더 고르기"), size: .small) { picks = .work }
            }
        }
        if let fault { Hint(fault, .info) }
        if asksOver {
            Confirm(found.taken ?? "", yes: say("바꾸기")) {
                asksOver = false
                bring(found, replaces: true)
            } no: {
                asksOver = false
            }
        } else {
            MovingButtons {
                GlassButton(say("다른 폴더"), size: .small) { picks = .old }
                GlassButton(say("가져오기"), nil, .main, size: .small) {
                    if found.taken == nil { bring(found, replaces: false) } else { asksOver = true }
                }
            }
        }
    }

    // MARK: 하는 일

    private func look(isFirst: Bool = false) async {
        (step, fault, asksOver) = (.looking, nil, false)
        do throws(Fault) {
            step = .seen(try await plop.look(at: move))
        } catch {
            step = .missing(isFirst ? nil : error.line)
        }
        if case .seen = step { shown(true) } else { shown(false) }
    }

    private func chose(_ folder: URL, as kind: Folder) {
        switch kind {
        case .old: move = API.Move(from: folder.path(percentEncoded: false))
        case .work: move.work = folder.path(percentEncoded: false)
        }
        Task { await look() }
    }

    private func bring(_ found: Moving, replaces: Bool) {
        (step, fault) = (.busy(found), nil)
        var move = move
        move.replaces = replaces
        Task {
            do throws(Fault) {
                step = .done(try await plop.bring(move))
            } catch {
                (step, fault) = (.seen(found), error.line)
            }
        }
    }
}

// MARK: - 다 가져온 뒤

/// 남은 할 일: 폰 넘겨받기, 다시 켜기.
private struct MovingEnd: View {
    let moved: Moving
    let folder: String
    let ended: () -> Void
    @State private var phones: [String] = []
    @State private var hasPhones = false
    @State private var fault: String?
    @State private var isBusy = false
    @Environment(Plop.self) private var plop
    @Environment(\.macHand) private var hand

    var body: some View {
        MovingWords(say("가져왔어요"), moved.brief)
        MovingDetail(found: moved)
        if !phones.isEmpty {
            HStack(spacing: Space.medium) {
                MovingWords(phones.count == 1 ? say("‘\(phones[0])’도 넘겨받을까요") : say("폰 \(phones.count)대도 넘겨받을까요"), say("옛 plop 을 끈 뒤에 누르면 다시 잇지 않아도 돼요"))
                if hasPhones {
                    Glyph(.check, 14, .semibold).foregroundStyle(Tone.strong).accessibilityLabel(say("넘겨받았어요"))
                } else {
                    GlassButton(say("넘겨받기"), size: .small) { bringPhones() }.disabled(isBusy)
                }
            }
        }
        if let fault { Hint(fault, .info) }
        if hand.restart == nil || !moved.needsRestart {
            ForEach(moved.next, id: \.self) { Hint($0) }
        }
        MovingButtons {
            if moved.needsRestart, let restart = hand.restart {
                Hint(say("다시 켜야 가져온 설정이 들어와요")).frame(maxWidth: .infinity, alignment: .leading)
                GlassButton(say("plop 다시 켜기"), nil, .main, size: .small) { start(restart) }.disabled(isBusy)
            } else {
                GlassButton(say("마치기"), nil, .main, size: .small, action: ended)
            }
        }
        .task { phones = await plop.oldPhones(in: folder) }
    }

    private func bringPhones() {
        (isBusy, fault) = (true, nil)
        Task {
            do throws(Fault) {
                _ = try await plop.bringPhones(from: folder)
                hasPhones = true
            } catch { fault = error.line }
            isBusy = false
        }
    }

    private func start(_ restart: @escaping () async -> Bool) {
        (isBusy, fault) = (true, nil)
        Task {
            if await restart() { ended() } else { fault = say("다시 켜지 못했어요. plop 을 끄고 다시 열어 주세요.") }
            isBusy = false
        }
    }
}

// MARK: - 조각

/// 무엇이 오고, 무엇이 남고, 무엇을 다시 넣어야 하는지. 접어 두고 볼 사람만 편다.
private struct MovingDetail: View {
    let found: Moving
    @State private var isOpen = false

    var body: some View {
        VStack(alignment: .leading, spacing: Space.medium) {
            Button { withAnimation(Move.small) { isOpen.toggle() } } label: {
                HStack(spacing: 5) {
                    Text(isOpen ? say("접기") : say("자세히 보기")).type(.sub, .medium)
                    Glyph(.down, 10, .semibold).rotationEffect(.degrees(isOpen ? 180 : 0))
                }
                .foregroundStyle(Tone.muted)
                .frame(minHeight: Extent.touch)
                .contentShape(Rectangle())
            }
            .buttonStyle(.plain)
            if isOpen {
                part(found.isPreview ? say("가져올 것") : say("가져온 것"), found.brought)
                part(say("꺼 둔 채로 오는 것"), found.off)
                part(say("다시 넣어야 하는 것"), found.again)
                part(say("두고 오는 것"), found.left)
                part(say("읽지 못한 것"), found.hurt)
            }
        }
    }

    @ViewBuilder private func part(_ title: String, _ lines: [Moving.Line]) -> some View {
        if !lines.isEmpty {
            VStack(alignment: .leading, spacing: 6) {
                Text(title).type(.sub, .semibold).foregroundStyle(Tone.text)
                ForEach(lines) { line in
                    VStack(alignment: .leading, spacing: 1) {
                        HStack(alignment: .firstTextBaseline) {
                            Text(line.what).type(.sub).foregroundStyle(Tone.text).frame(maxWidth: .infinity, alignment: .leading)
                            if line.count > 0 { Text(line.count.formatted()).type(.sub).foregroundStyle(Tone.faint).monospacedDigit() }
                        }
                        if let note = line.note { Text(note).type(.sub).foregroundStyle(Tone.faint) }
                    }
                }
            }
        }
    }
}

private struct MovingWords: View {
    let title: String
    let sub: String?

    init(_ title: String, _ sub: String?) { (self.title, self.sub) = (title, sub) }

    var body: some View {
        VStack(alignment: .leading, spacing: 2) {
            Text(title).type(.row, .medium).foregroundStyle(Tone.strong)
            if let sub { Text(sub).type(.sub).foregroundStyle(Tone.muted) }
        }
        .fixedSize(horizontal: false, vertical: true)
        .frame(maxWidth: .infinity, alignment: .leading)
    }
}

private struct MovingWait: View {
    let title: String
    let sub: String?

    init(_ title: String, _ sub: String? = nil) { (self.title, self.sub) = (title, sub) }

    var body: some View {
        HStack(spacing: Space.medium) {
            PlopDesign.Mark.running
            MovingWords(title, sub)
        }
    }
}

/// 카드 아래의 단추들. 오른쪽에 모은다.
private struct MovingButtons<Content: View>: View {
    @ViewBuilder let content: Content

    var body: some View {
        HStack(spacing: Space.small) { content }.frame(maxWidth: .infinity, alignment: .trailing)
    }
}

private extension Moving {
    /// "프로젝트 12, 스레드 340, 메모 90"
    var brief: String? {
        let shown = brought.filter { $0.count > 0 }.prefix(5).map { "\($0.what) \($0.count.formatted())" }
        return shown.isEmpty ? nil : shown.joined(separator: ", ")
    }
}
