import SwiftUI

/// 자리마다 그 화면. 두 앱이 함께 쓴다.
public struct PlaceView: View {
    private let place: Place

    public init(_ place: Place) { self.place = place }

    public var body: some View {
        #if os(macOS)
        PlaceDesk(place) { shared }
        #else
        shared
        #endif
    }

    @ViewBuilder private var shared: some View {
        switch place {
        case .home: HomeView()
        case .turns: TurnsView()
        case .todo(let id): TodoView(id)
        case .record: RecordView()
        case .bench: BenchView()
        case .thread(let id, let at): ThreadView(id, at: at)
        case .newThread(let project): NewThreadView(project: project)
        case .job(let id): JobView(id)
        case .seat(let id, let again): SeatPage(job: id, again: again)
        case .result(let id): ResultView(job: id)
        case .drafts(let id): DraftsWide(job: id)
        case .changes(let id): ChangesView(job: id)
        case .clash(let id): ClashView(job: id)
        case .pull(let id): PullView(job: id)
        case .branch(let id): BranchView(job: id)
        case .show(let show): ShowView(show)
        case .words(let text): WordsPage(text: text)
        default: more
        }
    }

    @ViewBuilder private var more: some View {
        switch place {
        case .projects: ProjectsView()
        case .room(let name, let part): RoomView(name, at: part)
        case .receipt(let id, let room):
            #if os(iOS)
            RoomReceipt(id: id, room: room)
            #else
            EmptyView()
            #endif
        case .folder(let path, let root): FolderView(path, in: root)
        case .page(let path, let root): PageView(path, in: root)
        case .terminal(let id): TerminalView(id)
        case .memos: MemosView()
        case .memo(let id): MemoView(id)
        case .tips, .tip: MemosView(.found)
        case .made(let project): MadeView(in: project)
        case .auto(let part): AutoView(part)
        case .booking(let id): BookingView(id)
        case .addon(let id): AddonView(id)
        case .plan(let id): PlanView(id)
        case .watch: AutoView(.signals)
        case .calendar: AutoView(.bookings)
        case .brains: AutoView(.addons)
        case .memory(let id): SettingView(.me, at: id.map { "sheet.\($0)" } ?? "sheets")
        default: rest
        }
    }

    @ViewBuilder private var rest: some View {
        switch place {
        case .settings(let page, let at): if let page { SettingView(page, at: at) } else { SettingsView() }
        case .trash: TrashView()
        case .archive: ArchiveView()
        case .search:
            #if os(iOS)
            SearchView()
            #else
            SearchDesk()
            #endif
        case .screen: ScreenView()
        case .pair: PairView()
        case .help: HelpView()
        default: EmptyView()
        }
    }
}
