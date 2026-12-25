import PlopData
import PlopDesign
import SwiftUI

/// 메모에 붙인 사진과 파일. 사진은 네모난 작은 그림, 파일은 이름이 적힌 판이다.
struct MemoFiles: View {
    let files: [Memo.Attached]
    /// 목록의 줄에서는 작게 몇 개만 보이고 눌리지 않는다.
    var isSmall = false
    @Environment(\.go) private var go

    private static let most = 4
    private var side: CGFloat { isSmall ? 40 : 76 }

    var body: some View {
        let shown = isSmall ? files.prefix(Self.most) : files[...]
        ScrollView(.horizontal) {
            HStack(spacing: isSmall ? 6 : Space.small) {
                ForEach(shown) { file in
                    if isSmall { MemoFile(file: file, side: side) } else if let media = file.media {
                        Button { go(.show(Show(file.kind, media, name: file.name))) } label: { MemoFile(file: file, side: side) }
                            .buttonStyle(DimStyle())
                            .accessibilityLabel(file.name)
                    }
                }
                if files.count > shown.count { Text("+\(files.count - shown.count)").type(.tag).foregroundStyle(Tone.faint).padding(.leading, 2) }
            }
        }
        .scrollIndicators(.never)
        .scrollClipDisabled(!isSmall)
        .scrollDisabled(isSmall)
        .allowsHitTesting(!isSmall)
    }

    /// 화면 읽기가 줄 끝에 덧붙이는 말.
    static func spoken(_ files: [Memo.Attached]) -> String? {
        let pictures = files.count { $0.kind == .image }, rest = files.count - pictures
        let words = [pictures > 0 ? say("사진 \(pictures)장") : nil, rest > 0 ? say("파일 \(rest)개") : nil].compactMap(\.self).joined(separator: " ")
        return words.isEmpty ? nil : say("\(words) 붙음")
    }
}

private struct MemoFile: View {
    let file: Memo.Attached
    let side: CGFloat
    /// 그림을 얻지 못하면 이름으로 보인다.
    @State private var isLost = false

    private var isSmall: Bool { side < 50 }
    private var icon: Icon {
        switch file.kind {
        case .pdf: .rich
        case .audio: .wave
        default: .file
        }
    }

    var body: some View {
        if file.kind == .image, let path = file.media?.path, !isLost {
            Photo(path, width: side, height: side, radius: isSmall ? 9 : 14) { isLost = true }
        } else {
            HStack(spacing: 6) {
                Glyph(icon, isSmall ? 12 : 15, .medium)
                Text(file.name).type(isSmall ? .tag : .aside, .regular).lineLimit(1).truncationMode(.middle)
            }
            .foregroundStyle(Tone.muted)
            .padding(.horizontal, isSmall ? 10 : 14)
            .frame(height: side)
            .frame(maxWidth: isSmall ? 150 : 220)
            .background(Tone.fill, in: RoundedRectangle(cornerRadius: isSmall ? 9 : 14, style: .continuous))
        }
    }
}
