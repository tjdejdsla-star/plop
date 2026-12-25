import ImageIO
import PlopDesign
import PlopStore
import SwiftUI

/// 쓰는 글 위에 옆으로 늘어선 붙인 것들. 누르면 크게 보고, 준비하는 것이 있으면 끝에 도는 고리가 보인다.
struct FilesStrip: View {
    let pen: Pen
    @State private var looking: Attached?
    @State private var removed = 0
    @Environment(\.accessibilityReduceMotion) private var calm

    private static let side: CGFloat = pick(40, 48)

    var body: some View {
        ScrollViewReader { reader in
            ScrollView(.horizontal) {
                HStack(spacing: Space.small) {
                    ForEach(Array(pen.files.enumerated()), id: \.element.id) { index, file in piece(file, index).id(file.id) }
                    if pen.coming > 0 {
                        ProgressView().controlSize(.small).frame(width: Self.side, height: Self.side).accessibilityLabel(say("붙일 것을 준비하는 중"))
                    }
                }
                .scrollTargetLayout()
                .padding(.horizontal, 16)
                .animation(calm ? nil : .snappy(duration: 0.22), value: pen.files.map(\.id))
            }
            .scrollIndicators(.never)
            .scrollTargetBehavior(.viewAligned)
            .fadesEdges()
            .frame(height: Self.side + 8)
            .onChange(of: pen.files.map(\.id)) { old, new in
                guard looking == nil, new.count > old.count, let last = new.last, !old.contains(last) else { return }
                withAnimation(calm ? nil : .snappy(duration: 0.24)) { reader.scrollTo(last, anchor: .trailing) }
            }
        }
        .feel(removed)
        #if os(iOS)
        .fullScreenCover(item: $looking) { FilesLook(pen: pen, first: $0.id) }
        #else
        .sheet(item: $looking) { FilesLook(pen: pen, first: $0.id) }
        #endif
    }

    private func piece(_ file: Attached, _ index: Int) -> some View {
        HStack(spacing: 0) {
            Button { looking = file } label: {
                HStack(spacing: Space.small) {
                    FileTile(file: file, side: Self.side)
                    if file.thumb == nil {
                        Text(file.name).type(.sub).foregroundStyle(Tone.text).lineLimit(1).truncationMode(.middle).frame(maxWidth: 118, alignment: .leading)
                    }
                }
                .contentShape(Rectangle())
            }
            .accessibilityLabel(say("\(index + 1)번째 \(file.name) 확인"))
            .help(say("첨부 확인 및 순서 변경"))
            Button {
                pen.detach(file.id)
                removed += 1
            } label: {
                Image(systemName: "xmark.circle.fill").font(.system(size: 17)).symbolRenderingMode(.hierarchical).foregroundStyle(Tone.faint)
                    .frame(width: pick(30, 44), height: Self.side)
                    .contentShape(Rectangle())
            }
            .accessibilityLabel(file.dropWords)
            .accessibilityHint(say("\(index + 1)번째 첨부"))
            .help(say("입력창에서 빼기"))
        }
        .buttonStyle(.plain)
        .padding([.vertical, .leading], 4)
        .background(Tone.line.opacity(0.5), in: RoundedRectangle(cornerRadius: 14, style: .continuous))
        .transition(.scale(scale: 0.9).combined(with: .opacity))
    }
}

extension Pen {
    /// 붙인 것이나 곧 붙을 것이 있나.
    var hasFiles: Bool { !files.isEmpty || coming > 0 }

    /// 말이 가리킨 그림을 찾아 붙였으면 그 알림.
    var foundWords: String? {
        guard let found else { return nil }
        let count = files.count { $0.isFound }
        guard count > 0 else { return nil }
        return found.isShot ? say("최근 스크린샷 \(count)장을 붙였어요. 한 번 더 누르면 함께 보내요") : say("최근 사진 \(count)장을 붙였어요. 한 번 더 누르면 함께 보내요")
    }
}

extension View {
    /// 붙이지 못했으면 까닭을 창으로 알린다. 쓰는 칸마다 한 번.
    func tellsRefusal(_ pen: Pen) -> some View {
        alert(pen.refusal?.title ?? "", isPresented: Binding { pen.refusal != nil } set: { if !$0 { pen.refusal = nil } }, presenting: pen.refusal) { why in
            #if os(iOS)
            if why == .shut { Button(say("설정 열기")) { if let url = URL(string: UIApplication.openSettingsURLString) { UIApplication.shared.open(url) } } }
            #endif
            Button(say("확인"), role: .cancel) {}
        } message: {
            Text($0.line)
        }
    }
}

private extension Attached {
    var dropWords: String {
        switch kind {
        case .picture: say("사진 빼기")
        case .film: say("영상 빼기")
        case .sound, .paper: say("파일 빼기")
        }
    }
}

/// 붙인 것 하나의 작은 그림. 그림이 없으면 무엇인지 알리는 기호.
struct FileTile: View {
    let file: Attached
    let side: CGFloat
    @State private var picture: CGImage?

    var body: some View {
        let shape = RoundedRectangle(cornerRadius: side * 0.2)
        ZStack {
            if let picture {
                Image(decorative: picture, scale: 1).resizable().scaledToFill()
            } else if file.thumb == nil {
                Glyph(icon, side * 0.4).foregroundStyle(Tone.strong)
            }
        }
        .frame(width: side, height: side)
        .background(Tone.line.opacity(0.48))
        .clipShape(shape)
        .overlay { shape.strokeBorder(Tone.strong.opacity(0.09), lineWidth: 0.75) }
        .onAppear { if picture == nil { picture = Self.open(file.thumb) } }
    }

    private var icon: Icon {
        switch file.kind {
        case .picture: .photo
        case .film: .film
        case .sound: .wave
        case .paper: .file
        }
    }

    private static func open(_ thumb: Data?) -> CGImage? {
        guard let thumb, let source = CGImageSourceCreateWithData(thumb as CFData, nil) else { return nil }
        return CGImageSourceCreateImageAtIndex(source, 0, nil)
    }
}

extension View {
    /// 옆으로 더 굴릴 것이 있는 쪽의 끝만 흐린다.
    func fadesEdges() -> some View { modifier(Edges()) }
}

private struct Edges: ViewModifier {
    @State private var hidden: Edge.Set = []

    func body(content: Content) -> some View {
        content
            .onScrollGeometryChange(for: Edge.Set.self) { space in
                var out: Edge.Set = []
                if space.contentOffset.x + space.contentInsets.leading > 1 { out.insert(.leading) }
                if space.contentOffset.x + space.containerSize.width < space.contentSize.width + space.contentInsets.trailing - 1 { out.insert(.trailing) }
                return out
            } action: { hidden = $1 }
            .mask {
                HStack(spacing: 0) {
                    LinearGradient(colors: [hidden.contains(.leading) ? .clear : .black, .black], startPoint: .leading, endPoint: .trailing).frame(width: 22)
                    Rectangle()
                    LinearGradient(colors: [.black, hidden.contains(.trailing) ? .clear : .black], startPoint: .leading, endPoint: .trailing).frame(width: 22)
                }
                .allowsHitTesting(false)
            }
    }
}
