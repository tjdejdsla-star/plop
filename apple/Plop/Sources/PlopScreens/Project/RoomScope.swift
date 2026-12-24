#if os(iOS)
import PlopData
import PlopDesign
import PlopStore
import SwiftUI

/// 아이폰의 "보낼 곳". 고른 것은 아래 단추를 눌러야 방의 쓰는 칸에 놓인다.
struct RoomScope: View {
    let name: String
    let isNew: Bool
    @State private var aims: [Aim] = []
    @Environment(Plop.self) private var plop
    @Environment(\.leave) private var leave

    var body: some View {
        Leaf(say("보낼 곳"), .plain, back: say("취소")) {
            Loaded(plop.threads.bench, asLine: Space.side) { _ in
                ScrollViewReader { place in
                    ScrollView {
                        ScopeList(project: name, aims: $aims) { place.scrollTo($0, anchor: UnitPoint(x: 0.5, y: 0.4)) }
                            .padding(.horizontal, Space.side)
                            .padding(.bottom, 16)
                            .frame(maxWidth: Extent.home)
                            .frame(maxWidth: .infinity)
                    }
                    .scrollDismissesKeyboard(.interactively)
                    .lifts()
                }
            } wait: {
                ProgressView().frame(maxWidth: .infinity, maxHeight: .infinity, alignment: .top).padding()
            }
            .bottomBar {
                WideButton(aims.isEmpty ? say("프로젝트 전체") : say("\(aims.count)개 스레드 선택")) {
                    plop.pens[.room(name)].targets = aims
                    leave?()
                }
                .disabled(plop.threads.bench.value == nil || !aims.fits(plop.threads.board.rooms[name] ?? []))
            }
        }
        .onAppear { aims = isNew ? [Aim()] : plop.pens[.room(name)].targets }
    }
}

/// 화면 아래에 놓이는 넓은 으뜸 단추.
struct WideButton: View {
    private let words: String
    private let action: () -> Void
    @Environment(\.isEnabled) private var isOn

    init(_ words: String, action: @escaping () -> Void) {
        self.words = words
        self.action = action
    }

    var body: some View {
        Button(action: action) {
            Text(words).type(.body, .semibold).foregroundStyle(Tone.page)
                .frame(maxWidth: .infinity, minHeight: 48)
                .background(Tone.strong, in: Capsule())
                .contentShape(Capsule())
        }
        .buttonStyle(PressStyle())
        .opacity(isOn ? 1 : 0.5)
        .padding(.horizontal, Space.side)
        .padding(.top, 8)
    }
}

/// 쓰는 칸 위의 알약: 고른 스레드들. 누르면 다시 고른다.
struct ScopePill: View {
    let name: String
    let aims: [Aim]
    @Environment(\.go) private var go

    var body: some View {
        Button { go(.room(name, .hand)) } label: {
            HStack(spacing: 7) {
                Glyph(.branch, 13, .medium)
                Text(aims.count == 1 ? aims[0].title : say("\(aims.count)개 스레드")).lineLimit(1)
                Glyph(.down, 10)
            }
            .type(13, .medium)
            .foregroundStyle(Tone.strong)
            .padding(.horizontal, 15)
            .frame(minHeight: 38)
            .background(Tone.card, in: Capsule())
            .contentShape(Capsule())
        }
        .buttonStyle(PressStyle())
        .accessibilityHint(say("보낼 곳과 개별 요청 수정"))
    }
}
#endif
