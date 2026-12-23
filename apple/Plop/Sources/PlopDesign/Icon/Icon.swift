import SwiftUI

/// 앱에서 쓰는 그림의 전부. 뜻으로 부르고, 모양은 여기에서만 정한다.
public nonisolated enum Icon: String, CaseIterable, Sendable {
    // 큰 자리
    case plop, project, work, memo, made, auto, usage, grid
    // 여닫고 옮기기
    case menu, back, next, down, choose, close, dots, plus, send, bottom, open, widen, listSide, noteSide
    // 찾고 고르기
    case search, settings, talk, history, write, filter, steps, check, undo, retry
    // 담기
    case mic, stop, camera, photo, clip, keyboard, folder
    // 스레드와 결과
    case pin, unpin, unread, bell, mute, move, rename, archive, trash, shield, share, copy, reply, link
    // 결과의 종류
    case web, text, rich, file, tray
    // 설정
    case spark, gauge, sun, mac, help, wave, disk

    /// SF Symbol 이름. 없으면 직접 그린다.
    var symbol: String? {
        switch self {
        case .plop, .work, .menu, .shield, .folder: nil
        case .project: "folder"
        case .memo: "note.text"
        case .made: "shippingbox"
        case .auto: "repeat"
        case .usage: "chart.bar"
        case .grid: "circle.grid.2x2"
        case .back: "chevron.left"
        case .next: "chevron.right"
        case .down: "chevron.down"
        case .choose: "chevron.up.chevron.down"
        case .close: "xmark"
        case .dots: "ellipsis"
        case .plus: "plus"
        case .send: "arrow.up"
        case .bottom: "arrow.down"
        case .open: "arrow.up.right.square"
        case .widen: "arrow.up.left.and.arrow.down.right"
        case .listSide: "sidebar.left"
        case .noteSide: "sidebar.right"
        case .search: "magnifyingglass"
        case .settings: "gearshape"
        case .talk: "bubble.left"
        case .history: "clock.arrow.circlepath"
        case .write: "square.and.pencil"
        case .filter: "slider.horizontal.3"
        case .steps: "list.bullet"
        case .check: "checkmark"
        case .undo: "arrow.uturn.backward"
        case .retry: "arrow.clockwise"
        case .mic: "mic"
        case .stop: "stop.fill"
        case .camera: "camera"
        case .photo: "photo"
        case .clip: "paperclip"
        case .keyboard: "keyboard"
        case .pin: "pin"
        case .unpin: "pin.slash"
        case .unread: "circlebadge"
        case .bell: "bell"
        case .mute: "bell.slash"
        case .move: "arrow.turn.down.right"
        case .rename: "pencil"
        case .archive: "archivebox"
        case .trash: "trash"
        case .share: "square.and.arrow.up"
        case .copy: "doc.on.doc"
        case .reply: "text.bubble"
        case .link: "link"
        case .web: "macwindow"
        case .text: "doc.text"
        case .rich: "doc.richtext"
        case .file: "doc"
        case .tray: "tray"
        case .spark: "sparkle"
        case .gauge: "gauge.with.dots.needle.33percent"
        case .sun: "sun.max"
        case .mac: "display"
        case .help: "questionmark.circle"
        case .wave: "waveform"
        case .disk: "externaldrive"
        }
    }

    /// 눈에 가운데로 보이게 옮길 만큼. 글씨 크기에 대한 비율이다.
    var nudge: CGSize {
        switch self {
        case .back: CGSize(width: -0.06, height: 0)
        case .share: CGSize(width: 0, height: -0.05)
        case .write: CGSize(width: 0.03, height: -0.04)
        default: .zero
        }
    }

    /// 직접 그린 모양. 고른 자리에서는 속이 찬다.
    func vector(filled: Bool) -> Vector? {
        switch self {
        case .plop: .plop
        case .work: filled ? .workFilled : .work
        case .memo: filled ? .memoFilled : nil
        case .menu: .menu
        case .shield: .shield
        case .folder: filled ? .folderFilled : .folder
        default: nil
        }
    }
}

/// 그림 하나. `Glyph(.search)`, 고른 탭은 `Glyph(.project, 20, .medium, filled: true)`
public struct Glyph: View {
    private let icon: Icon
    private let size: CGFloat
    private let weight: Font.Weight
    private let filled: Bool
    @Environment(\.dynamicTypeSize) private var textSize

    /// 줄 앞에 놓일 때의 크기.
    public static let usual: CGFloat = pick(15, 18)

    public init(_ icon: Icon, _ size: CGFloat = Glyph.usual, _ weight: Font.Weight = .regular, filled: Bool = false) {
        self.icon = icon
        self.size = size
        self.weight = weight
        self.filled = filled
    }

    public var body: some View {
        let side = size * TypeStep.head.factor(textSize)
        mark(side)
            .offset(x: icon.nudge.width * side, y: icon.nudge.height * side)
            .accessibilityHidden(true)
    }

    @ViewBuilder private func mark(_ side: CGFloat) -> some View {
        if let vector = icon.vector(filled: filled) {
            VectorMark(vector: vector, side: side, weight: weight)
        } else if let symbol = icon.symbol {
            Image(systemName: symbol)
                .symbolRenderingMode(.monochrome)
                .symbolVariant(filled ? .fill : .none)
                .font(.system(size: side, weight: weight))
        }
    }
}
