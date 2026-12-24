#if os(iOS)
import PhotosUI
import PlopDesign
import SwiftUI

extension View {
    /// 사진첩을 반쯤 펴서 보인다. 끌어 올리면 모든 사진이고, 바깥을 눌러 닫아도 골라 둔 것은 `picked` 로 간다.
    /// `back` 은 고르지 않고 더하기로 돌아갈 때.
    func photoShelf(isPresented: Binding<Bool>, most: Int, back: @escaping () -> Void, picked: @escaping ([PhotosPickerItem]) -> Void) -> some View {
        modifier(PhotoShelf(isPresented: isPresented, most: most, back: back, picked: picked))
    }
}

private struct PhotoShelf: ViewModifier {
    @Binding var isPresented: Bool
    let most: Int
    let back: () -> Void
    let picked: ([PhotosPickerItem]) -> Void
    @State private var chosen: [PhotosPickerItem] = []
    @State private var isGoingBack = false

    func body(content: Content) -> some View {
        content.sheet(isPresented: $isPresented, onDismiss: finish) {
            PhotoGrid(most: most, chosen: $chosen) { isGoingBack in
                self.isGoingBack = isGoingBack
                isPresented = false
            }
        }
    }

    private func finish() {
        let all = chosen
        if isGoingBack {
            isGoingBack = false
            back()
        } else if !all.isEmpty {
            chosen = []
            picked(all)
        }
    }
}

/// 사진 칸과 그 아래의 단추 줄. 시스템의 선택기가 멎어도 단추는 듣는다.
private struct PhotoGrid: View {
    let most: Int
    @Binding var chosen: [PhotosPickerItem]
    /// 참이면 더하기로 돌아간다.
    let close: (Bool) -> Void
    @State private var size = PresentationDetent.medium
    @State private var half = PresentationDetent.medium
    @State private var showsSystem = false
    @State private var direct: [PhotosPickerItem] = []
    @State private var width: CGFloat = 0
    /// iPad 에서 앨범 이름을 시스템 글자 크기 그대로 볼지. 그 열은 너비가 정해져 있어 큰 글자에서 낱말이 잘린다.
    @AppStorage("wideAlbumNames") private var keepsBigNames = false
    @Environment(\.dynamicTypeSize) private var type
    private var isWide: Bool { size == .large }
    private var hasAlbums: Bool { isWide && width >= 700 }

    var body: some View {
        VStack(spacing: 0) {
            // 펴도 다시 만들지 않는다. 고른 것과 차례가 남는다
            PhotosPicker(selection: $chosen, maxSelectionCount: most, selectionBehavior: .continuousAndOrdered, matching: .any(of: [.images, .videos]), photoLibrary: .shared()) { EmptyView() }
                .photosPickerStyle(.inline)
                .dynamicTypeSize(...(hasAlbums && !keepsBigNames ? DynamicTypeSize.xxxLarge : .accessibility5))
                .photosPickerDisabledCapabilities([.selectionActions])
                .photosPickerAccessoryVisibility(isWide ? .visible : .hidden, edges: .top)
                .photosPickerAccessoryVisibility(.hidden, edges: .bottom)
                .tint(Tone.strong)
                .frame(maxWidth: .infinity, maxHeight: .infinity)
                .clipped()
            buttons.fixedSize(horizontal: false, vertical: true).background(.ultraThinMaterial)
        }
        .onGeometryChange(for: CGFloat.self, of: \.size.width) { width in
            let isHalf = !isWide
            self.width = width
            half = .height(max(345, min(width - 24, 536) * 1.25))
            if isHalf { size = half }
        }
        .presentationDetents([half, .large], selection: $size)
        .presentationDragIndicator(.hidden)
        .presentationCornerRadius(32)
        .background { Button("", action: back).keyboardShortcut("[", modifiers: .command).opacity(0).accessibilityHidden(true) }
        .photosPicker(isPresented: $showsSystem, selection: $direct, maxSelectionCount: most, selectionBehavior: .ordered, matching: .any(of: [.images, .videos]), photoLibrary: .shared())
        .onChange(of: direct) {
            guard !direct.isEmpty else { return }
            chosen = direct
            close(false)
        }
    }

    private func back() { if isWide { withAnimation(Move.screen) { size = half } } else { close(true) } }

    private var buttons: some View {
        HStack(spacing: 6) {
            Button(action: back) {
                Glyph(.back, 17, .semibold)
            }
            .buttonBorderShape(.circle)
            .frame(width: 44, height: 44)
            .accessibilityLabel(isWide ? say("사진 축소") : say("첨부 메뉴"))
            .keyboardShortcut(.cancelAction)
            Spacer(minLength: 0)
            if hasAlbums, type.isAccessibilitySize {
                Button(keepsBigNames ? say("글씨 맞춤") : say("큰 글씨")) { keepsBigNames.toggle() }
                    .accessibilityLabel(keepsBigNames ? say("앨범 이름을 너비에 맞추기") : say("앨범 이름을 시스템 글자 크기로 보기"))
            }
            if !isWide {
                Button(say("모든 사진")) { withAnimation(Move.screen) { size = .large } }.keyboardShortcut("p", modifiers: [.command, .shift])
            }
            if chosen.isEmpty {
                Button(say("기본 선택기")) { showsSystem = true }.accessibilityLabel(say("시스템 사진 선택기"))
            }
            if !chosen.isEmpty || isWide {
                Button(chosen.isEmpty ? say("닫기") : say("\(chosen.count)개 붙이기")) { close(false) }
                    .buttonStyle(.glassProminent)
                    .tint(Tone.strong)
                    .foregroundStyle(Tone.inverse)
                    .keyboardShortcut("a", modifiers: [.command, .shift])
            }
        }
        .buttonStyle(.glass)
        .controlSize(.large)
        .tint(.primary)
        .font(.subheadline.weight(.semibold))
        .lineLimit(1)
        .minimumScaleFactor(0.75)
        .padding(.horizontal, 12)
        .padding(.vertical, 9)
        .dynamicTypeSize(...DynamicTypeSize.xxLarge)
    }
}
#endif
