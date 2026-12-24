#if os(macOS)
import PlopData
import PlopDesign
import PlopStore
import SwiftUI

/// 넓힌 입력창. 뒤의 쓰는 칸과 같은 것을 고치고, 보내기도 그 칸이 한다.
public struct WideWindow: View {
    private let pen: Pen
    private let close: () -> Void
    @Environment(Plop.self) private var plop
    @Environment(\.sheetRoom) private var room

    public init(_ pen: Pen, close: @escaping () -> Void) {
        self.pen = pen
        self.close = close
    }

    public var body: some View {
        SheetFrame(pen.place(plop) ?? "plop", close: close) {
            WriteBar.large(pen.target, plop, tall: min(370, max(165, room - 327)), close: close)
                .environment(\.barMost, .infinity)
                // 틀이 두른 여백(24, 15)을 이 창의 것(22)으로
                .padding(.horizontal, -Extent.barSide - 2)
                .padding(.vertical, 7)
        }
    }
}

/// 보낼 내용. 무엇이 어디로 가는지 보내기 전에 한눈에 본다.
public struct LookWindow: View {
    private let pen: Pen
    private let close: () -> Void
    @Environment(Plop.self) private var plop

    public init(_ pen: Pen, close: @escaping () -> Void) {
        self.pen = pen
        self.close = close
    }

    public var body: some View {
        SheetFrame(say("보낼 내용"), close: close) {
            VStack(alignment: .leading, spacing: 14) {
                heading(pen.targets.isEmpty ? place : say("공통 요청"), pen.seat)
                facts
                if !pen.text.isEmpty { Text(pen.text).textSelection(.enabled) }
                ForEach(pen.files) { Tag(.clip, $0.name) }
                ForEach(pen.targets) { aim in
                    Divider()
                    heading(aim.name, aim.engine.map { Engines.Seat(engine: $0) } ?? pen.seat, level: level(of: aim))
                    Text(aim.isFull ? aim.words : say("공통 요청")).textSelection(.enabled)
                }
            }
            .padding(.vertical, 8)
        } foot: {
            Spacer(minLength: 0)
            DeskPill(say("취소"), isBig: true, action: close)
            DeskPill(pen.targets.isEmpty ? say("보내기") : say("\(pen.targets.count)개 스레드에 보내기"), isMain: true, isBig: true) {
                close()
                pen.ask()
            }
            .disabled(!pen.isReady)
        }
        .task { plop.settings.permission.know() }
    }

    private func name(_ seat: Engines.Seat?) -> String {
        guard let seat else { return say("자동") }
        return plop.settings.engines.value?.all.first { $0.id == seat.engine }?.name ?? seat.engine
    }

    private func heading(_ words: String, _ seat: Engines.Seat?, level: Level? = nil) -> some View {
        HStack(spacing: 10) {
            Text(words).type(14, .semibold)
            Spacer(minLength: 0)
            if let level { Text(level.title).type(12.5, level == .full ? .semibold : .medium).foregroundStyle(level == .full ? Tone.strong : Tone.muted).fixedSize() }
            HStack(spacing: 7) {
                if let ai = seat.flatMap({ AI(engine: $0.engine, model: $0.model) }) { EngineDot(ai.dot, side: 7) } else { Circle().fill(Tone.faint).frame(width: 6, height: 6) }
                Text(name(seat)).lineLimit(1)
            }
            .accessibilityElement(children: .combine)
        }
    }

    private var facts: some View {
        VStack(alignment: .leading, spacing: 6) {
            Tag(.folder, pen.folder?.path ?? say("폴더 자동 찾기"))
            ForEach(pen.folder?.refs ?? [], id: \.self) { Tag(.text, $0.path) }
            Tag(.shield, pen.levelWords(base), tint: pen.isFree(base) ? Tone.free : nil).accessibilityLabel(say("권한 방식") + ", " + pen.levelWords(base))
        }
        .type(12.5)
        .foregroundStyle(Tone.muted)
    }

    private var base: Heritage { Heritage(pen, plop, thread: pen.thread, project: project) }

    /// 나눠 맡긴 스레드 가운데 하나만 단계가 다르면 그 줄에 적는다.
    private func level(of aim: Aim) -> Level? {
        guard pen.level == nil, pen.targets.count > 1, let level = plop.settings.permission.value?.level(thread: aim.thread, project: project, engine: aim.engine ?? pen.seat?.engine) else { return nil }
        return level == base.one ? nil : level
    }
    private var project: String? {
        if case .room(let name) = pen.target { return name }
        return pen.whole ?? pen.project ?? pen.thread.flatMap { plop.threads.open($0).chat?.project }
    }

    private var place: String {
        switch pen.target {
        case .home, .new: pen.project.map { say("\($0) 전체") } ?? say("프로젝트 자동")
        case .room(let name): name.isEmpty ? say("전체") : say("\(name) 전체")
        case .thread: pen.whole.map { say("\($0) 전체") } ?? pen.place(plop) ?? say("이 스레드")
        case .job, .memo: pen.place(plop) ?? ""
        }
    }
}

private struct Tag: View {
    let icon: Icon
    let words: String
    let tint: Color?

    init(_ icon: Icon, _ words: String, tint: Color? = nil) { (self.icon, self.words, self.tint) = (icon, words, tint) }

    var body: some View {
        HStack(alignment: .firstTextBaseline, spacing: 8) {
            Glyph(icon, 13).foregroundStyle(tint ?? Tone.muted).frame(width: 16)
            Text(words)
        }
    }
}

extension Pen {
    var thread: Int? { if case .thread(let id) = target { id } else { nil } }

    /// 이 칸이 놓인 자리의 이름.
    func place(_ plop: Plop) -> String? {
        switch target {
        case .home: nil
        case .new(let project): project ?? say("새 스레드")
        case .thread(let id): plop.threads.open(id).chat?.title
        case .room(let name): name
        case .job: say("이 결과")
        case .memo: say("이 메모")
        }
    }
}
#endif
