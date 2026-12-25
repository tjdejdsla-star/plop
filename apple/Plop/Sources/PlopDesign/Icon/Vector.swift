import SwiftUI

/// 직접 그린 작은 그림. 선은 절대 좌표의 M, L, C, Q, Z 로 적는다.
nonisolated struct Vector: Sendable {
    let path: Path
    let box: CGSize
    /// 이 글씨 크기일 때 box 그대로 그린다.
    let natural: CGFloat
    /// 선 그림의 굵기. 없으면 속을 채운다.
    var stroke: CGFloat?
    /// 겹쳐 그린 데도 채운다. 글자의 기둥과 고리가 그렇다.
    var isJoined = false

    init(_ box: CGSize, at natural: CGFloat, stroke: CGFloat? = nil, isJoined: Bool = false, _ text: String) {
        self.box = box
        self.natural = natural
        self.stroke = stroke
        self.isJoined = isJoined
        path = Self.read(text)
    }

    private static func read(_ text: String) -> Path {
        var path = Path()
        let scanner = Scanner(string: text)
        func point() -> CGPoint { CGPoint(x: scanner.scanDouble() ?? 0, y: scanner.scanDouble() ?? 0) }
        while let command = scanner.scanCharacter() {
            switch command {
            case "M": path.move(to: point())
            case "L": path.addLine(to: point())
            case "C":
                let first = point(), second = point()
                path.addCurve(to: point(), control1: first, control2: second)
            case "Q":
                let control = point()
                path.addQuadCurve(to: point(), control: control)
            default: path.closeSubpath()
            }
        }
        return path
    }
}

extension Vector {
    /// 메뉴의 글과 같은 색으로 칠해지는 그림 한 장. 속을 채우는 것에만 쓴다.
    func image(_ side: CGFloat) -> Image {
        let scale = side / natural
        let size = CGSize(width: box.width * scale, height: box.height * scale)
        let shape = path.applying(CGAffineTransform(scaleX: scale, y: scale)).cgPath
        #if os(macOS)
        let picture = NSImage(size: size, flipped: true) { _ in
            guard let pen = NSGraphicsContext.current?.cgContext else { return false }
            pen.addPath(shape)
            pen.fillPath(using: .evenOdd)
            return true
        }
        picture.isTemplate = true
        return Image(nsImage: picture)
        #else
        let picture = UIGraphicsImageRenderer(size: size).image { pen in
            pen.cgContext.addPath(shape)
            pen.cgContext.fillPath(using: .evenOdd)
        }
        return Image(uiImage: picture.withRenderingMode(.alwaysTemplate))
        #endif
    }
}

struct VectorMark: View {
    let vector: Vector
    let side: CGFloat
    let weight: Font.Weight

    var body: some View {
        let scale = side / vector.natural
        let shape = Outline(path: vector.path, scale: scale)
        ZStack {
            if let stroke = vector.stroke {
                shape.stroke(style: StrokeStyle(lineWidth: stroke * scale * thickness, lineCap: .butt, lineJoin: .round))
            } else {
                shape.fill(style: FillStyle(eoFill: !vector.isJoined))
            }
        }
        .frame(width: vector.box.width * scale, height: vector.box.height * scale)
    }

    /// SF Symbol 의 굵기 차이를 따라간다. 적어 둔 굵기는 medium 의 값이다.
    private var thickness: CGFloat {
        switch weight {
        case .ultraLight, .thin, .light: 0.7
        case .regular: 0.84
        case .semibold: 1.14
        case .bold, .heavy, .black: 1.3
        default: 1
        }
    }
}

private nonisolated struct Outline: Shape {
    let path: Path
    let scale: CGFloat

    func path(in rect: CGRect) -> Path {
        path.applying(CGAffineTransform(scaleX: scale, y: scale))
    }
}

nonisolated extension Vector {
    /// plop 의 여섯 방울.
    static let plop = Vector(CGSize(width: 100, height: 100), at: 82, """
        M18.18 60.98C25.32 60.98 31.1 66.76 31.1 73.9C31.1 81.04 25.32 86.82 18.18 86.82C11.04 86.82 5.26 81.04 5.26 73.9\
        C5.26 66.76 11.04 60.98 18.18 60.98Z\
        M60.84 9.49C66.53 9.49 71.15 14.11 71.15 19.8C71.15 25.49 66.53 30.11 60.84 30.11C55.15 30.11 50.53 25.49 50.53 19.8\
        C50.53 14.11 55.15 9.49 60.84 9.49Z\
        M82.9 30.3C87.2 30.3 91.2 32.2 93.9 35.5C99.7 42.5 97 53.5 88.7 57.2C87.5 57.8 84.9 58.5 83.7 58.6\
        C82.4 58.6 81.4 58.4 80.2 58.8C79 59.2 77.9 60 77.1 61C76.3 62 75.8 63.3 75.7 64.6C75.5 65.9 76 66.9 76.2 68.1\
        C76.7 70.1 76.7 72.2 76.4 74.1C74.6 84.2 63.4 89.7 54.4 84.8C45.9 80.4 43.9 68.9 50 61.6C52.8 58.4 56.9 56.6 61.1 56.4\
        C61.8 56.3 62.5 56.5 63.1 56.5C65.3 56.4 67.3 55.3 68.5 53.5C69.2 52.5 69.6 51.3 69.6 50C69.7 48.9 69.2 48 69 47\
        C68.8 46.1 68.9 44.4 68.9 43.5C69.4 36.2 75.6 30.3 82.9 30.3Z\
        M31.7 16.5C33.9 16.5 36 17.3 37.6 18.8C39.8 20.6 40.9 23.4 40.6 26.2C40.2 31.4 35.4 34.9 30.4 34.5\
        C29.4 34.4 28.7 33.9 27.7 34C26.6 34 25.6 34.5 24.8 35.2C24.1 35.9 23.6 36.7 23.4 37.7C23.1 39.3 23.6 39.5 23.7 40.7\
        C23.7 41.1 23.2 44 23 44.5C20.9 51.1 12.6 53.7 7.1 49.5C5.3 48.1 3.9 46.1 3.4 43.9C1.9 37.8 6.3 31.6 12.6 31.2\
        C13 31.1 15.3 31.1 15.5 31.2C16.7 31.4 16.8 32 18.4 31.9C19.5 31.8 20.5 31.4 21.3 30.7C22.1 30 22.6 29.1 22.8 28.1\
        C23 27.2 22.6 26.4 22.6 25.5C22.6 25.3 22.8 25 22.8 24.8C23.6 20.1 26.7 16.5 31.7 16.5Z
        """)

    /// 작업실. 왼쪽에 긴 칸 하나, 오른쪽에 둘.
    static let work = Vector(CGSize(width: 18.5, height: 17), at: 17, stroke: 1.65, """
        M3 0.82L15.5 0.82C16.7 0.82 17.68 1.8 17.68 3L17.68 14C17.68 15.2 16.7 16.18 15.5 16.18L3 16.18\
        C1.8 16.18 0.82 15.2 0.82 14L0.82 3C0.82 1.8 1.8 0.82 3 0.82ZM6.66 1L6.66 16M6.66 8.5L17.5 8.5
        """)

    static let workFilled = Vector(CGSize(width: 18.5, height: 17), at: 17, """
        M3 0L4.86 0C5.41 0 5.86 0.45 5.86 1L5.86 16C5.86 16.55 5.41 17 4.86 17L3 17C1.34 17 0 15.66 0 14L0 3C0 1.34 1.34 0 3 0Z\
        M8.46 0L15.5 0C17.16 0 18.5 1.34 18.5 3L18.5 6.7C18.5 7.25 18.05 7.7 17.5 7.7L8.46 7.7C7.91 7.7 7.46 7.25 7.46 6.7\
        L7.46 1C7.46 0.45 7.91 0 8.46 0Z\
        M8.46 9.3L17.5 9.3C18.05 9.3 18.5 9.75 18.5 10.3L18.5 14C18.5 15.66 17.16 17 15.5 17L8.46 17C7.91 17 7.46 16.55 7.46 16\
        L7.46 10.3C7.46 9.75 7.91 9.3 8.46 9.3Z
        """)

    /// 고른 메모. SF Symbol 에는 속을 채운 모양이 없다.
    static let memoFilled = Vector(CGSize(width: 18, height: 18), at: 17, """
        M4.5 0L13.5 0C15.99 0 18 2.01 18 4.5L18 13.5C18 15.99 15.99 18 13.5 18L4.5 18C2.01 18 0 15.99 0 13.5L0 4.5\
        C0 2.01 2.01 0 4.5 0Z\
        M4.68 5.27L13.32 5.27C13.79 5.27 14.17 5.65 14.17 6.12C14.17 6.59 13.79 6.97 13.32 6.97L4.68 6.97\
        C4.21 6.97 3.83 6.59 3.83 6.12C3.83 5.65 4.21 5.27 4.68 5.27Z\
        M4.68 8.51L13.32 8.51C13.79 8.51 14.17 8.89 14.17 9.36C14.17 9.83 13.79 10.21 13.32 10.21L4.68 10.21\
        C4.21 10.21 3.83 9.83 3.83 9.36C3.83 8.89 4.21 8.51 4.68 8.51Z\
        M4.68 11.75L10.08 11.75C10.55 11.75 10.93 12.13 10.93 12.6C10.93 13.07 10.55 13.45 10.08 13.45L4.68 13.45\
        C4.21 13.45 3.83 13.07 3.83 12.6C3.83 12.13 4.21 11.75 4.68 11.75Z
        """)

    /// 서랍을 여는 두 줄.
    static let menu = Vector(CGSize(width: 16, height: 9), at: 19, """
        M1 0L15 0C15.55 0 16 0.45 16 1C16 1.55 15.55 2 15 2L1 2C0.45 2 0 1.55 0 1C0 0.45 0.45 0 1 0Z\
        M1 7L10 7C10.55 7 11 7.45 11 8C11 8.55 10.55 9 10 9L1 9C0.45 9 0 8.55 0 8C0 7.45 0.45 7 1 7Z
        """)

    /// 권한. 번개 자리가 뚫린 방패.
    static let shield = Vector(CGSize(width: 16, height: 16), at: 16, """
        M8 0.8L14 3L14 7.6C14 11.4 11 14 8 15.2C5 14 2 11.4 2 7.6L2 3Z\
        M9.5 3.5L5 9.1L7.8 9.1L6.7 12.9L11.1 7L8.4 7Z
        """)

    private static let folderLine = """
        M0.75 2.5Q0.75 1.25 2 1.25L4.29 1.25L5.94 2.8L9 2.8Q10.25 2.8 10.25 4.05L10.25 8.5Q10.25 9.75 9 9.75\
        L2 9.75Q0.75 9.75 0.75 8.5Z
        """
    /// Mac 은 크게 그리되 선은 그대로다.
    private static let wideFolderLine = """
        M0.75 2.5Q0.75 1.25 2 1.25L5.85 1.25L8.1 2.8L13 2.8Q14.25 2.8 14.25 4.05L14.25 12.5Q14.25 13.75 13 13.75\
        L2 13.75Q0.75 13.75 0.75 12.5Z
        """
    private static let folderSide: CGFloat = pick(15, 11)

    /// 작성칸의 작업 폴더. AI 고리와 짝이라 선이 굵다.
    static let folder = Vector(CGSize(width: folderSide, height: folderSide), at: folderSide, stroke: 1.5, pick(wideFolderLine, folderLine))
    static let folderFilled = Vector(CGSize(width: folderSide, height: folderSide), at: folderSide, pick(wideFolderLine, folderLine))
}
