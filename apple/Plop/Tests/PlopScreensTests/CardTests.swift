#if os(macOS)
import AppKit
import PlopData
import PlopDesign
import PlopStore
import SwiftUI
import Testing
@testable import PlopScreens

@objc private protocol Spoken {
    @objc optional func accessibilityLabel() -> String?
    @objc optional func accessibilityTitle() -> String?
    @objc optional func accessibilityValue() -> Any?
    @objc optional func accessibilityChildren() -> [Any]?
}

/// 본체가 주는 카드의 보기를 모두 그려 본다. 사진은 `TEST_RUNNER_PLOP_PICTURES=폴더` 를 줄 때만 남긴다.
@Suite(.serialized) struct CardTests {
    private static let all: [String: JSON] = {
        let file = URL(filePath: #filePath).deletingLastPathComponent().deletingLastPathComponent().appending(path: "Examples/cards.json")
        return (try? Data(contentsOf: file)).flatMap { JSON(reading: $0) }?.fields ?? [:]
    }()

    private static let turns: [(String, Turn)] = all.keys.sorted().flatMap { name -> [(String, Turn)] in
        let json = all[name] ?? .null
        let inside = json["me"].list + [json]
        return inside.enumerated().compactMap { index, part in
            let chat = Chat(part).flatMap { Turn($0) }
            let own = (part["card"].on ? part["card"] : part)
            let need = own["acts"].list.isEmpty ? nil : Need(own)
            return (chat ?? need.map { Turn($0, in: 3, title: "책방 첫 화면") }).map { ("\(name)-\(index)", $0) }
        }
    }

    private static let finishes: [(String, Finish)] = all.keys.sorted().flatMap { name -> [(String, Finish)] in
        (Detail(all[name] ?? .null)?.items ?? []).compactMap { if case .result(let finish) = $0 { ("\(name)-\(finish.job)-\(finish.round)", finish) } else { nil } }
    }

    @Test func there_is_something_to_draw() {
        #expect(Self.turns.count >= 20 && Self.finishes.count >= 8)
    }

    /// 좁은 폰, 옆 칸, 넓은 칸에서 옆으로 넘치지 않는다. 글씨를 크게 해도.
    @Test(arguments: [300, 390, 640], [DynamicTypeSize.large, .accessibility2]) func no_card_is_wider_than_its_place(width: CGFloat, size: DynamicTypeSize) {
        for (name, turn) in Self.turns {
            for (face, view) in [("온", TurnCard(turn)), ("머리", TurnCard(turn, .head)), ("작은", TurnCard(turn, .small))] {
                fits(view, "\(name) \(face)", width, size)
            }
        }
        for (name, finish) in Self.finishes { fits(ResultCard(finish, in: 3), name, width, size) }
    }

    /// 눈으로 못 보는 사람에게도 단추 이름이 닿는다. 화면에 안 나온 단추는 여기서도 없다.
    @Test func every_button_on_a_card_is_there() throws {
        for (name, turn) in Self.turns {
            let words = spoken(TurnCard(turn).frame(width: 640))
            guard turn.need.hold == nil else {
                #expect(words.contains(say("취소")), "\(name): 몇 초를 기다리는 동안은 거두는 단추만 있다")
                continue
            }
            #expect(words.contains { $0.contains(turn.need.text) }, "\(name): 물음이 없다")
            for act in turn.need.acts where act.move != .none {
                #expect(words.contains { $0.contains(act.label) }, "\(name): '\(act.label)' 이 없다")
            }
            if let line = turn.need.line { #expect(words.contains { $0.contains(line) }, "\(name): '\(line)' 이 없다") }
        }
    }

    @Test func every_line_of_a_result_is_there() throws {
        for (name, finish) in Self.finishes {
            let words = spoken(ResultCard(finish, in: 3).frame(width: 640))
            let parts = [finish.head, finish.missed, finish.checking ?? finish.foot].compactMap(\.self) + finish.lines.map(\.text)
                + finish.lines.flatMap(\.acts).map(\.label) + (finish.isLatest ? finish.next.prefix(3).map(\.label) : [])
            for part in parts { #expect(words.contains { $0.contains(part) }, "\(name): '\(part)' 이 없다") }
        }
    }

    @Test(.enabled(if: ProcessInfo.processInfo.environment["PLOP_PICTURES"] != nil)) func pictures() throws {
        for dark in [false, true] {
            try shoot("turns", Self.turns.map { AnyView(TurnCard($0.1)) }, dark)
            try shoot("results", Self.finishes.map { AnyView(ResultCard($0.1, in: 3)) }, dark)
        }
    }

    // MARK: 도구

    private func dressed(_ view: some View) -> some View { view.furnished(by: .sample) }

    private func fits(_ view: some View, _ name: String, _ width: CGFloat, _ size: DynamicTypeSize) {
        let host = NSHostingController(rootView: dressed(view).environment(\.dynamicTypeSize, size))
        let taken = host.sizeThatFits(in: CGSize(width: width, height: 10_000))
        #expect(taken.width <= width + 0.5, "\(name) 이 \(Int(width)) 에서 \(Int(taken.width)) 로 넘친다")
        #expect(taken.height > 30, "\(name) 에 그려진 것이 없다")
    }

    private func spoken(_ view: some View) -> [String] {
        // SwiftUI 는 화면 읽기가 켜져 있을 때만 접근성 나무를 짓는다. 이 시험에게만 켜진 것으로 알린다
        NSApplication.shared.perform(NSSelectorFromString("accessibilitySetValue:forAttribute:"), with: true, with: "AXEnhancedUserInterface")
        let window = NSWindow(contentRect: CGRect(x: -30_000, y: -30_000, width: 700, height: 2_000), styleMask: .borderless, backing: .buffered, defer: false)
        window.isReleasedWhenClosed = false
        let host = NSHostingView(rootView: dressed(view))
        window.contentView = host
        host.layoutSubtreeIfNeeded()
        defer { window.contentView = nil }
        var words: [String] = []
        func walk(_ thing: Any, _ depth: Int) {
            guard depth < 40 else { return }
            // 나무의 마디는 규약을 다 따르지 않아 있는 것만 부른다
            let part = unsafeBitCast(thing as AnyObject, to: Spoken.self)
            words += [part.accessibilityLabel?(), part.accessibilityValue?() as? String, part.accessibilityTitle?()].compactMap { $0 ?? nil }
            for child in (part.accessibilityChildren?() ?? nil) ?? [] { walk(child, depth + 1) }
        }
        walk(host, 0)
        return words
    }

    private func shoot(_ name: String, _ views: [AnyView], _ dark: Bool) throws {
        let folder = URL(filePath: try #require(ProcessInfo.processInfo.environment["PLOP_PICTURES"]))
        try FileManager.default.createDirectory(at: folder, withIntermediateDirectories: true)
        for start in stride(from: 0, to: views.count, by: 8) {
            let page = VStack(spacing: 12) { ForEach(start..<min(start + 8, views.count), id: \.self) { views[$0] } }
                .padding(16).frame(width: 420).background(dark ? Color.black : .white).environment(\.colorScheme, dark ? .dark : .light)
            let camera = ImageRenderer(content: dressed(page))
            camera.scale = 2
            let image = try #require(camera.cgImage)
            try #require(NSBitmapImageRep(cgImage: image).representation(using: .png, properties: [:]))
                .write(to: folder.appending(path: "\(name)-\(start / 8)-\(dark ? "dark" : "light").png"))
        }
    }
}
#endif
