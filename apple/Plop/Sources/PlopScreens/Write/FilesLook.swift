import ImageIO
import PlopDesign
import PlopStore
import SwiftUI

/// 붙인 것을 보내기 전에 크게 본다. 넘기고, 차례를 바꾸고, 뺀다.
struct FilesLook: View {
    let pen: Pen
    @State private var now: Attached.ID
    @Environment(\.dismiss) private var dismiss
    @Environment(\.accessibilityReduceMotion) private var calm
    #if os(iOS)
    @Environment(\.verticalSizeClass) private var tall
    private var isLow: Bool { tall == .compact }
    #else
    private let isLow = false
    #endif

    init(pen: Pen, first: Attached.ID) {
        self.pen = pen
        _now = State(initialValue: first)
    }

    private var ids: [Attached.ID] { pen.files.map(\.id) }
    private var move: Animation? { calm ? nil : .snappy(duration: 0.25, extraBounce: 0) }

    var body: some View {
        GeometryReader { space in
            // 좁으면 앞뒤 단추를 아래로 내려 필름 줄이 다 들어갈 자리를 준다
            page(below: isLow || space.size.width < 452)
        }
        .foregroundStyle(Tone.strong)
        .background(Tone.page.ignoresSafeArea())
        #if os(macOS)
        .frame(minWidth: 460, idealWidth: 760, maxWidth: 1260, minHeight: 350, idealHeight: 620, maxHeight: 940)
        .presentationSizing(.fitted)
        #endif
        .feel(ids)
        .onChange(of: ids) { if !ids.contains(now) { dismiss() } }
    }

    private func page(below: Bool) -> some View {
        VStack(spacing: 0) {
            if let index = ids.firstIndex(of: now) {
                head(pen.files[index], index)
                stage(pen.files[index])
                if pen.files.count > 1, !isLow {
                    HStack(spacing: 0) {
                        if !below { step(-1, index) }
                        GeometryReader { Reel(files: pen.files, now: $now, width: $0.size.width, move: move) }.frame(height: 54)
                        if !below { step(1, index) }
                    }
                    .frame(maxWidth: min(590, CGFloat(pen.files.count) * 62 + (below ? 6 : 94)))
                    .padding(.horizontal, 8)
                    .padding(.top, 12)
                }
                acts(index, below: below)
            }
        }
    }

    private func head(_ file: Attached, _ index: Int) -> some View {
        HStack(spacing: 8) {
            Text(file.name).font(.headline).lineLimit(1).truncationMode(.middle)
            if pen.files.count > 1 {
                Text(verbatim: "\(index + 1) / \(pen.files.count)").font(.subheadline.monospacedDigit()).foregroundStyle(Tone.faint).fixedSize()
            }
            Spacer(minLength: 0)
            GlassButton(say("완료"), nil, .main) { dismiss() }.keyboardShortcut(.cancelAction)
        }
        .padding(.horizontal, 20)
        .padding(.vertical, 10)
    }

    @ViewBuilder private func stage(_ file: Attached) -> some View {
        #if os(iOS)
        TabView(selection: $now) {
            ForEach(pen.files) { FileStage(file: $0).tag($0.id) }
        }
        .tabViewStyle(.page(indexDisplayMode: .never))
        .frame(maxWidth: .infinity, maxHeight: .infinity)
        #else
        FileStage(file: file).id(file.id).frame(maxWidth: .infinity, maxHeight: .infinity).clipped()
        #endif
    }

    // MARK: 아래의 단추

    private func acts(_ index: Int, below: Bool) -> some View {
        HStack(spacing: 4) {
            if pen.files.count > 1 {
                if below {
                    step(-1, index)
                    step(1, index)
                    Divider().frame(height: 20).padding(.horizontal, 6)
                }
                shift(-1, index)
                shift(1, index)
                Spacer(minLength: 4)
            }
            Button { remove(index) } label: {
                Label(say("빼기"), systemImage: "minus.circle").frame(minWidth: 44, minHeight: 44).contentShape(Rectangle())
            }
            .help(say("입력창에서 빼기"))
        }
        .font(.callout.weight(.medium))
        .buttonStyle(.plain)
        .padding(.horizontal, 18)
        .padding(.vertical, 6)
        .frame(maxWidth: 390)
    }

    private func remove(_ index: Int) {
        let old = now
        if pen.files.count > 1 { now = ids[index + 1 < ids.count ? index + 1 : index - 1] } else { dismiss() }
        pen.detach(old)
    }

    /// 앞이나 뒤의 것을 본다.
    private func step(_ by: Int, _ index: Int) -> some View {
        let words = by < 0 ? say("이전 첨부") : say("다음 첨부")
        return Button { withAnimation(move) { now = ids[index + by] } } label: {
            Image(systemName: by < 0 ? "chevron.left" : "chevron.right").frame(width: 44, height: 44).contentShape(Rectangle())
        }
        .buttonStyle(.plain)
        .disabled(!ids.indices.contains(index + by))
        .keyboardShortcut(by < 0 ? .leftArrow : .rightArrow, modifiers: [])
        .accessibilityLabel(words)
        .help(words)
    }

    /// 보고 있는 것의 차례를 한 칸 옮긴다.
    private func shift(_ by: Int, _ index: Int) -> some View {
        let isBack = by < 0
        let words = isBack ? say("한 칸 앞으로") : say("한 칸 뒤로")
        return Button { withAnimation(move) { pen.shift(now, by: by) } } label: {
            ViewThatFits(in: .horizontal) {
                HStack(spacing: 5) {
                    if isBack { Image(systemName: "arrow.left") }
                    Text(isBack ? say("앞으로") : say("뒤로"))
                    if !isBack { Image(systemName: "arrow.right") }
                }
                .fixedSize()
                .padding(.horizontal, 10)
                Image(systemName: isBack ? "arrow.left.to.line" : "arrow.right.to.line")
            }
            .frame(minWidth: 44, minHeight: 44)
            .contentShape(Rectangle())
        }
        .disabled(!ids.indices.contains(index + by))
        .keyboardShortcut(isBack ? .leftArrow : .rightArrow, modifiers: .option)
        .accessibilityLabel(words)
        .help(words)
    }
}

/// 붙인 것 모두를 작게 늘어놓은 줄.
private struct Reel: View {
    let files: [Attached]
    @Binding var now: Attached.ID
    let width: CGFloat
    let move: Animation?

    var body: some View {
        let count = CGFloat(max(1, files.count))
        let gap = max(4, min(10, floor((width - 16 - count * 52) / max(1, count - 1))))
        let side = max(44, min(52, floor((width - 16 - gap * (count - 1)) / count)))
        ScrollViewReader { reader in
            ScrollView(.horizontal) {
                HStack(spacing: gap) {
                    ForEach(Array(files.enumerated()), id: \.element.id) { index, file in
                        Button { withAnimation(move) { now = file.id } } label: {
                            FileTile(file: file, side: side - 6).padding(3)
                                .overlay { RoundedRectangle(cornerRadius: 12).strokeBorder(file.id == now ? Tone.strong : .clear, lineWidth: 2) }
                        }
                        .buttonStyle(.plain)
                        .accessibilityLabel(say("\(index + 1)번째 \(file.name)"))
                        .accessibilityAddTraits(file.id == now ? .isSelected : [])
                        .id(file.id)
                    }
                }
                .padding(.horizontal, 8)
            }
            .scrollIndicators(.never)
            .fadesEdges()
            .defaultScrollAnchor(.center, for: .alignment)
            .onAppear { reader.scrollTo(now, anchor: .center) }
            .onChange(of: now) { withAnimation(move) { reader.scrollTo(now, anchor: .center) } }
        }
    }
}

/// 하나를 크게. 그림이 아니면 무엇인지와 크기만.
private struct FileStage: View {
    let file: Attached
    @State private var picture: CGImage?
    @State private var isLost = false

    var body: some View {
        Group {
            if let picture {
                ZoomImage(picture: picture, name: say("보낼 사진"))
            } else if file.kind != .picture || isLost {
                VStack(spacing: 12) {
                    FileTile(file: file, side: 96)
                    Text(isLost ? say("사진을 크게 열지 못했어요") : file.name).lineLimit(3).truncationMode(.middle).multilineTextAlignment(.center)
                    Text(Int64(file.file.data.count), format: .byteCount(style: .file)).font(.subheadline).foregroundStyle(Tone.faint)
                }
                .padding(.horizontal, 24)
            } else {
                ProgressView()
            }
        }
        .frame(maxWidth: .infinity, maxHeight: .infinity)
        .task(id: file.id) {
            guard file.kind == .picture else { return }
            picture = await Self.open(file.file.data)
            isLost = picture == nil
        }
    }

    @concurrent private nonisolated static func open(_ data: Data) async -> CGImage? {
        guard let source = CGImageSourceCreateWithData(data as CFData, nil) else { return nil }
        let how: [CFString: Any] = [
            kCGImageSourceCreateThumbnailFromImageAlways: true, kCGImageSourceCreateThumbnailWithTransform: true,
            kCGImageSourceShouldCacheImmediately: true, kCGImageSourceThumbnailMaxPixelSize: 2048,
        ]
        return CGImageSourceCreateThumbnailAtIndex(source, 0, how as CFDictionary)
    }
}
