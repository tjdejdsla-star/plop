import PlopDesign
import PlopScreens
import PlopStore
import SwiftUI

/// 아이폰 앱의 맨 바깥: 이어 둔 컴퓨터가 없으면 첫 실행, 있으면 탭.
struct PhoneRoot: View {
    private let hooks: Hooks
    @State private var pairer: Pairer
    /// 컴퓨터 없이 둘러보는 중이면 지어낸 자료의 가게.
    @State private var tour: Computers?
    @State private var knock: Knock?
    @State private var isOpening = Opening.claim()
    @AppStorage("started") private var hasStarted = false
    @Environment(\.scenePhase) private var phase

    init(_ hooks: Hooks) {
        self.hooks = hooks
        _pairer = State(initialValue: Pairer(hooks.links, family: Paired.family))
    }

    private var links: Links { hooks.links }
    private var shown: Computers { tour ?? links.computers }

    var body: some View {
        inside
            .dropsKeys()
            .overlay { if isOpening { Opening { isOpening = false }.transition(.opacity) } }
            #if DEBUG
            .shotLook()
            #endif
            .environment(shown)
            .environment(links)
            .environment(pairer)
            .onChange(of: phase, initial: true) { _, phase in
                if phase == .active { hooks.appear() } else if phase == .background { hooks.vanish() }
            }
            .onOpenURL { hooks.knock = Knock($0) }
            .onChange(of: hooks.knock, initial: true) { _, new in answer(new) }
            .onChange(of: pairer.joined) { if pairer.joined != nil { tour = nil } }
            #if DEBUG
            .task { await practise() }
            #endif
    }

    @ViewBuilder private var inside: some View {
        if let plop = shown.plop, !isFirst, !isHello {
            PhoneShell(plop: plop, links: links, isTour: tour != nil, knock: $knock)
                .environment(\.endTour, tour == nil ? nil : Leave { tour = nil })
                .asksNoticeAgain(plop, isTour: tour != nil)
                .id(ObjectIdentifier(plop))
        } else if let plop = shown.plop, !isHello {
            FirstView { hasStarted = true }.furnished(by: plop)
        } else if links.isLocked {
            Tone.page.ignoresSafeArea()
        } else {
            StartView { tour = Computers.tour() }.groundwork()
                .task(id: phase) { if phase == .active { await pairer.seek() } }
        }
    }

    /// 막 이은 뒤 첫 한 줄을 맡겨 보는 장면. 한 번뿐이다.
    private var isFirst: Bool {
        #if DEBUG
        if !Paired.isReal { return ["first", "notice"].contains(Trial.start) }
        #endif
        return !hasStarted && tour == nil
    }

    /// 찍을 때: 이어 둔 것이 있어도 첫 장면을 보인다.
    private var isHello: Bool {
        #if DEBUG
        Trial.start == "hello" && tour == nil
        #else
        false
        #endif
    }

    private func answer(_ new: Knock?) {
        guard let new else { return }
        hooks.knock = nil
        switch new {
        case .pair(let ticket): pairer.take(ticket)
        case .torn(let why): pairer.fail(why)
        case .place, .write: break
        }
        // 탭이 아직 없으면(첫 실행) 잇는 것만 듣는다
        if shown.plop != nil { knock = new }
    }

    #if DEBUG
    /// 찍고 시험할 때 실행 인자로 잇기의 장면을 연다.
    private func practise() async {
        if Trial.cuts { for computer in links.computers.all { try? await links.unpair(computer.id) } }
        guard let ticket = Trial.ticket else {
            switch Trial.start {
            case "scan": pairer.scan()
            case "fail": pairer.fail(say("컴퓨터에 닿지 않아요. 잠시 뒤에 다시 해 주세요."))
            case "tour": tour = Computers.tour()
            default: break
            }
            return
        }
        pairer.read(ticket)
        if Trial.joins { pairer.join() }
    }
    #endif
}
