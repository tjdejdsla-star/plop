import SwiftUI

/// 앱에서 쓰는 그림의 전부. 뜻으로 부르고, 모양은 여기에서만 정한다.
/// 값은 SF Symbol 의 이름이고, own 으로 시작하는 것은 직접 그린다.
public nonisolated enum Icon: String, CaseIterable, Sendable {
    // 큰 자리
    case plop = "own.plop", project = "folder", work = "own.work", memo = "note.text"
    case made = "shippingbox", cube, auto = "repeat", usage = "chart.bar", grid = "circle.grid.2x2"
    // 여닫고 옮기기
    case menu = "own.menu", back = "chevron.left", next = "chevron.right", down = "chevron.down"
    case choose = "chevron.up.chevron.down", close = "xmark", dots = "ellipsis", plus, minus
    case send = "arrow.up", sendRound = "arrow.up.circle.fill", bottom = "arrow.down", open = "arrow.up.right.square", out = "arrow.up.right", fill = "arrow.up.left"
    case widen = "arrow.up.left.and.arrow.down.right", listSide = "sidebar.left", noteSide = "sidebar.right"
    case listOpen = "sidebar.squares.leading", noteOpen = "rectangle.trailinghalf.inset.filled"
    case floorSide = "dock.rectangle", floorOpen = "rectangle.bottomthird.inset.filled"
    // 찾고 고르기
    case panes = "rectangle.split.3x1", cycle = "arrow.2.squarepath"
    case search = "magnifyingglass", settings = "gearshape", talk = "bubble.left", history = "clock.arrow.circlepath", clock
    case write = "square.and.pencil", filter = "slider.horizontal.3", steps = "list.bullet", check = "checkmark"
    case detail = "list.bullet.rectangle", point = "cursorarrow"
    case undo = "arrow.uturn.backward", retry = "arrow.clockwise", turning = "arrow.triangle.2.circlepath"
    // 담기
    case mic, stop = "stop.fill", halt = "stop.circle", quit = "stop", pause = "pause.fill", rest = "pause", camera, photo, clip = "paperclip", keyboard, folder = "own.folder"
    // 스레드와 결과
    case pin, pinned = "pin.fill", unpin = "pin.slash", hand = "arrow.right", unread = "circlebadge", bell, mute = "bell.slash", move = "arrow.turn.down.right"
    case rename = "pencil", archive = "archivebox", unarchive = "tray.and.arrow.up", trash, shield = "own.shield", share = "square.and.arrow.up"
    case copy = "doc.on.doc", cursor = "text.cursor", reply = "text.bubble", answer = "arrowshape.turn.up.left", link, look = "eye", branch = "arrow.triangle.branch", manage = "folder.badge.gearshape", lostFolder = "folder.badge.questionmark", all = "tray.full", gather = "arrow.turn.down.left"
    case done = "checkmark.circle", keep = "bookmark", unkeep = "bookmark.slash"
    // 결과의 종류
    case result = "text.below.photo", web = "macwindow", page = "safari", fit = "rectangle.compress.vertical", text = "doc.text", rich = "doc.richtext", plain = "doc.plaintext", file = "doc", table = "tablecells", slide = "rectangle.on.rectangle", film, video = "play.rectangle", tray
    // 설정
    case spark = "sparkle", sparks = "sparkles", gauge = "gauge.with.dots.needle.33percent", sun = "sun.max", moon, half = "circle.lefthalf.filled", mac = "display"
    case help = "questionmark.circle", wave = "waveform", disk = "externaldrive", calendar
    case person, who = "person.crop.circle", newWho = "person.crop.circle.badge.plus", key, phone = "iphone", puzzle = "puzzlepiece.extension", info = "info.circle", update = "arrow.down.circle", save = "arrow.down.to.line"
    case report = "exclamationmark.bubble", warn = "exclamationmark.triangle", alert = "exclamationmark", lost = "icloud.slash", torn = "photo.badge.exclamationmark", ring = "bell.badge", play, hold = "pause.circle", sleep = "moon.zzz"
    case server = "server.rack", code = "chevron.left.forwardslash.chevron.right", mail = "envelope", site = "globe"
    case devices = "laptopcomputer.and.iphone", pulse = "waveform.path.ecg", drive = "internaldrive", drop, copies = "square.on.square"
    case hive = "circle.hexagongrid", tiles = "square.grid.2x2", press = "button.programmable", command, roam = "arrow.up.and.down.and.arrow.left.and.right", lock, power, scan = "qrcode.viewfinder"
    case notebook = "laptopcomputer", mini = "macmini", studio = "macstudio", tower = "macpro.gen3", desktop = "desktopcomputer"

    /// 눈에 가운데로 보이게 옮길 만큼. 글씨 크기에 대한 비율이다.
    var nudge: CGSize {
        switch self {
        case .back: CGSize(width: -0.06, height: 0)
        case .share: CGSize(width: 0, height: -0.05)
        case .write: CGSize(width: 0.03, height: -0.04)
        default: .zero
        }
    }

    /// 안쪽을 옅게 채워 그리는 것.
    var isLayered: Bool {
        switch self {
        case .mac, .devices, .notebook, .desktop, .mini, .studio, .tower, .phone: true
        default: false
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
        let side = size * TypeStep.markFactor(textSize)
        mark(side)
            .offset(x: icon.nudge.width * side, y: icon.nudge.height * side)
            .accessibilityHidden(true)
    }

    @ViewBuilder private func mark(_ side: CGFloat) -> some View {
        if let vector = icon.vector(filled: filled) {
            VectorMark(vector: vector, side: side, weight: weight)
        } else {
            Image(systemName: icon.rawValue)
                // 화면이 있는 그림은 안쪽이 옅게 차야 한다. 그 밖은 한 색이다
                .symbolRenderingMode(icon.isLayered ? .hierarchical : .monochrome)
                .symbolVariant(filled ? .fill : .none)
                .font(.system(size: side, weight: weight))
        }
    }
}
