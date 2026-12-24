import PlopDesign
import PlopScreens
import PlopStore
import SwiftUI

/// 하던 일 위에 뜨는 창: 찾기, 새 프로젝트, 보낼 곳, 맡긴 요청, 메모, 단축키, 설정. 바깥을 누르거나 esc 로 닫힌다.
struct OverWindow: View {
    let studio: Studio
    let over: Studio.Over
    @Environment(Plop.self) private var plop: Plop?
    @State private var isBusy = false

    var body: some View {
        GeometryReader { space in
            ZStack {
                Color.black.opacity(isSettings ? 0.28 : 0.33)
                    .contentShape(Rectangle())
                    .onTapGesture { if !isBusy { close() } }
                    .accessibilityLabel(say("닫기"))
                    .accessibilityAddTraits(.isButton)
                switch over {
                case .find:
                    SearchDesk(root: plop.flatMap(studio.project), deeds: deeds, close: close)
                        .frame(width: min(622, max(275, space.size.width - 44)))
                        .fixedSize(horizontal: false, vertical: true)
                        .overSheet(16)
                        .padding(.top, max(28, space.size.height * 0.14))
                        .frame(maxHeight: .infinity, alignment: .top)
                case .keys:
                    KeysSheet(close: close)
                        .frame(width: min(495, max(275, space.size.width - 44)))
                        .frame(maxHeight: max(268, space.size.height - 56))
                        .fixedSize(horizontal: false, vertical: true)
                        .overSheet(20)
                case .project:
                    ProjectMaker { name in
                        close()
                        if let name { studio.go(.room(name)) }
                    }
                    .overFrame(495, in: space.size)
                case .scope(let name, let isNew):
                    if let plop { ScopeWindow(name, isNew: isNew, pen: pen(name, plop), close: close).id(over).overFrame(620, in: space.size) }
                case .receipt(let id, let room): ReceiptWindow(id, in: room, close: close).id(over).overFrame(620, in: space.size)
                case .note(let name): NoteWindow(name, close: close).overFrame(495, in: space.size)
                case .settings(let place):
                    SettingsSheet(studio: studio, place: place)
                        .frame(width: min(912, space.size.width - 48), height: min(666, space.size.height - 64))
                        .overSheet(16)
                }
            }
            .frame(maxWidth: .infinity, maxHeight: .infinity)
        }
        .environment(\.go, Go { studio.go($0) })
        .onPreferenceChange(SheetBusy.self) { isBusy = $0 }
        .onAppear(perform: stand)
        .background { Button("", action: { if !isBusy { close() } }).keyboardShortcut(.cancelAction).opacity(0).accessibilityHidden(true) }
    }

    private var isSettings: Bool { if case .settings = over { true } else { false } }
    private func close() { studio.over = nil }

    /// 다른 데를 보다가 연 창이면 그 프로젝트의 방을 뒤에 편다.
    private func stand() {
        guard let room = over.room, let plop, studio.project(plop) != room || !studio.isAtDesk else { return }
        studio.go(.room(room))
        studio.over = over
    }

    /// 지금 보고 있는 쓰는 칸.
    private func pen(_ room: String, _ plop: Plop) -> Pen {
        if let id = studio.thread, studio.project(plop) == room { plop.pens[.thread(id)] } else { plop.pens[.room(room)] }
    }

    /// 찾기에서 이름으로 부르는 창의 일.
    private var deeds: [SearchDeed] {
        let hands = Hands(studio, plop)
        return [
            SearchDeed(say("새 프로젝트"), .plus, "new project 만들기") { studio.over = .project },
            SearchDeed(say("plop 과 나눈 대화"), .talk, "chat history 지난 대화") { studio.openTalk() },
            SearchDeed(say("단축키와 상태 안내"), .keyboard, "shortcuts help 글쇠") { studio.over = .keys },
            SearchDeed(say("새로 고침"), .retry, "refresh reload") { hands(.refresh) },
        ]
    }
}

/// 설정과 도움말, 휴지통. 안에서 고른 쪽도 이 창에서 열리고, 그 밖의 화면으로 가면 창이 닫힌다.
private struct SettingsSheet: View {
    let studio: Studio
    let place: Place

    var body: some View {
        PlaceView(place)
            .id(face)
            .environment(\.ground, Tone.page)
            .environment(\.leave, Leave { studio.over = nil })
            .environment(\.go, Go { studio.go($0) })
    }

    /// 설정은 쪽을 바꿔도 왼쪽 목록과 찾던 말이 남는다.
    private var face: AnyHashable { if case .settings = place { "settings" } else { place } }
}

private extension View {
    /// 제 높이만큼만 서는 창.
    func overFrame(_ width: CGFloat, in room: CGSize) -> some View {
        environment(\.sheetRoom, room.height)
            .frame(width: min(width, max(275, room.width - 44)))
            .fixedSize(horizontal: false, vertical: true)
            .overSheet(20, line: 1, shade: (0.23, 42, 18))
    }

    /// 떠 있는 창의 판.
    func overSheet(_ radius: CGFloat, line: CGFloat = 0.5, shade: (Double, CGFloat, CGFloat) = (0.18, 28, 10)) -> some View {
        let shape = RoundedRectangle(cornerRadius: radius, style: .continuous)
        return background(Tone.page)
            .clipShape(shape)
            .overlay { shape.strokeBorder(Tone.edge, lineWidth: line).allowsHitTesting(false) }
            .shadow(color: .black.opacity(shade.0), radius: shade.1, y: shade.2)
            .accessibilityElement(children: .contain)
            .accessibilityAddTraits(.isModal)
    }
}
