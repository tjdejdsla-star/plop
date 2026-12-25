import PlopDesign
import PlopScreens
import PlopStore
import SwiftUI

/// 하던 일 위에 뜨는 창: 찾기, 새 프로젝트, 보낼 곳, 맡긴 요청, 메모, 단축키, 활동 기록, 좁은 창의 살펴보기, 설정. 바깥을 누르거나 esc 로 닫힌다.
struct OverWindow: View {
    let studio: Studio
    let over: Studio.Over
    @Environment(Plop.self) private var plop: Plop?
    @State private var isBusy = false

    var body: some View {
        GeometryReader { space in
            let room = space.size
            ZStack {
                Color.black.opacity(isSettings ? 0.28 : 0.33)
                    .contentShape(Rectangle())
                    .onTapGesture { if !isBusy { close() } }
                    .accessibilityLabel(say("닫기"))
                    .accessibilityAddTraits(.isButton)
                switch over {
                case .find:
                    SearchDesk(root: plop.flatMap(studio.project), deeds: deeds, close: close)
                        .frame(width: width(622, room))
                        .fixedSize(horizontal: false, vertical: true)
                        .overSheet()
                        .padding(.top, max(28, room.height * 0.14))
                        .frame(maxHeight: .infinity, alignment: .top)
                case .keys: KeysSheet(close: close).frame(width: width(495, room)).overDialog()
                case .late: LateSheet(studio: studio, close: close).frame(width: width(495, room)).overDialog()
                case .aside:
                    SheetFrame(say("검토"), isWhole: true, close: close) { AsidePane(studio: studio, width: width(840, room), isAlone: true) }
                        .frame(width: width(840, room))
                        .overDialog()
                case .project:
                    ProjectMaker { name in
                        close()
                        if let name { studio.go(.room(name)) }
                    }
                    .overFrame(width(495, room))
                case .scope(let name, let isNew):
                    if let plop { ScopeWindow(name, isNew: isNew, pen: pen(name, plop), close: close).id(over).overFrame(width(620, room)) }
                case .receipt(let id, let name): ReceiptWindow(id, in: name, close: close).id(over).overFrame(width(620, room))
                case .note(let name): NoteWindow(name, close: close).overFrame(width(495, room))
                case .wide(let target): if let plop { WideWindow(plop.pens[target], close: close).overFrame(width(840, room)) }
                case .look(let target): if let plop { LookWindow(plop.pens[target], close: close).overFrame(width(620, room)) }
                case .edit(let path, let root, _):
                    PaperWindow(path, in: root, close: close).frame(width: width(840, room)).overDialog()
                case .settings(let place):
                    SettingsSheet(studio: studio, place: place)
                        .environment(\.isSettingTight, room.width - 48 < 760)
                        .frame(width: min(912, room.width - 48), height: min(666, room.height - 64))
                        .overSheet()
                }
            }
            .frame(maxWidth: .infinity, maxHeight: .infinity)
            .environment(\.sheetRoom, room.height)
        }
        .environment(\.go, Go { studio.go($0) })
        .spotlit()
        .onPreferenceChange(SheetBusy.self) { isBusy = $0 }
        .onAppear(perform: stand)
        .background { Button("", action: { if !isBusy { close() } }).keyboardShortcut(.cancelAction).opacity(0).accessibilityHidden(true) }
    }

    /// 좁은 창에서는 양옆에 22 씩 남긴다.
    private func width(_ usual: CGFloat, _ room: CGSize) -> CGFloat { min(usual, max(275, room.width - 44)) }

    private var isSettings: Bool { if case .settings = over { true } else { false } }
    private func close() { if case .edit(_, _, isInside: true) = over { studio.over = .aside } else { studio.over = nil } }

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
    private var deeds: [[SearchDeed]] {
        let hands = Hands(studio, plop), room = studio.isAtDesk ? plop.flatMap(studio.project) : nil
        return [
            [SearchDeed(say("새 프로젝트"), .plus, "new project 만들기") { studio.over = .project }]
                + (room == nil ? [] : [SearchDeed(say("새 스레드"), .plus, "new thread 맡기기") { studio.start(in: room) }]),
            [
                SearchDeed(say("plop 과 나눈 대화"), .talk, "chat history 지난 대화") { studio.openTalk() },
                SearchDeed(say("작업 탭 열기"), .copies, "tabs workbench 모든 스레드") { studio.openAll() },
            ],
            [
                SearchDeed(say("단축키와 상태 안내"), .keyboard, "shortcuts help 글쇠") { studio.over = .keys },
                SearchDeed(say("새로 고침"), .retry, "refresh reload") { hands(.refresh) },
            ],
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

extension View {
    /// 제 높이만큼만 서는 창.
    fileprivate func overFrame(_ width: CGFloat) -> some View { frame(width: width).fixedSize(horizontal: false, vertical: true).overDialog() }
    /// 설정과 찾기의 판.
    func overSheet() -> some View { overPlate(16, line: 0.5, shade: 0.18, blur: 28, drop: 10) }
    /// 그 밖에 뜨는 창의 판.
    func overDialog() -> some View { overPlate(20, line: 1, shade: 0.23, blur: 42, drop: 18) }

    private func overPlate(_ radius: CGFloat, line: CGFloat, shade: Double, blur: CGFloat, drop: CGFloat) -> some View {
        let shape = RoundedRectangle(cornerRadius: radius, style: .continuous)
        return background(Tone.page)
            .clipShape(shape)
            .overlay { shape.strokeBorder(Tone.edge, lineWidth: line).allowsHitTesting(false) }
            .shadow(color: .black.opacity(shade), radius: blur, y: drop)
            .accessibilityElement(children: .contain)
            .accessibilityAddTraits(.isModal)
    }
}
