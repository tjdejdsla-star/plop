import PlopDesign
import PlopScreens
import PlopStore
import SwiftUI

/// 창의 바닥: 목록, 하던 일, 살펴보기. 목록은 바닥에 바로 놓이고 나머지는 카드로 떠 있다.
struct Floor: View {
    let studio: Studio
    @AppStorage("split.list") private var list = 280.0
    @AppStorage("split.cards") private var cards = 380.0

    var body: some View {
        let part = studio.aside.part(studio.thread, isWide: studio.width >= Fit.wide)
        let fit = Fit(studio, side: part != nil || !studio.aside.look(studio.thread).stack.isEmpty)
        let isCards = studio.scene.list == .turns
        let isWhole = !fit.hasMain && !fit.hasSide
        Split(isCards ? "cards" : "list", width: isCards ? 380 : 280, range: fit.list, shown: fit.hasList, whole: isWhole) {
            if let place = studio.scene.list { ListPane(studio: studio, place: place, isWhole: isWhole) }
        } main: {
            VStack(spacing: 0) {
                if !studio.isSolo { TabStrip(studio: studio) }
                Split("side", .trailing, width: 440, range: fit.side(beside: isCards ? cards : list), shown: fit.hasSide, whole: !fit.hasMain) {
                    AsidePane(studio: studio, part: part).card().padding(.leading, fit.hasMain ? Fit.gap / 2 : 0)
                } main: {
                    if let place = studio.scene.main { main(place, fit).card().padding(.trailing, fit.hasSide ? Fit.gap / 2 : 0) }
                }
            }
            .padding(.leading, fit.hasList ? Fit.gap / 2 : 0)
        }
        .id(isCards)
        .padding(.leading, studio.isSolo ? Fit.gap : 0)
        .padding(.trailing, Fit.gap)
        .environment(\.here, studio.scene.main)
        .background { Scout(studio: studio) }
    }

    private func main(_ place: Place, _ fit: Fit) -> some View {
        PlaceView(place).id(place.face)
            .environment(\.leave, fit.isTight ? Leave { studio.leaveMain() } : nil)
    }
}

private extension Place {
    /// 이것이 같으면 화면을 새로 짓지 않고 이어 쓴다. 설정은 쪽을 바꿔도 왼쪽 목록과 찾던 말이 남는다.
    var face: AnyHashable {
        switch self {
        case .thread(let id, _): id
        case .settings: "settings"
        default: self
        }
    }
}

private extension View {
    /// 읽고 만지는 큰 칸의 흰 판. isOn 이 거짓이면 바닥에 바로 놓인다(칸을 새로 짓지 않아 굴린 자리가 남는다).
    func card(_ isOn: Bool = true) -> some View {
        frame(maxWidth: .infinity, maxHeight: .infinity)
            .background(isOn ? Tone.page : .clear)
            .clipShape(RoundedRectangle(cornerRadius: isOn ? Round.large : 0))
            .overlay { RoundedRectangle(cornerRadius: Round.large).strokeBorder(Tone.line, lineWidth: 0.5).opacity(isOn ? 1 : 0).allowsHitTesting(false) }
    }
}

/// 왼쪽 목록 칸. 여기서 고른 것은 늘 하던 일 자리에 열린다. 곁에 연 것이 없으면(isWhole) 저 혼자 큰 칸이다.
private struct ListPane: View {
    let studio: Studio
    let place: Place
    let isWhole: Bool
    @Environment(Plop.self) private var plop
    @FocusState private var isHere: Bool

    var body: some View {
        PlaceView(place).id(place)
            .environment(\.ground, isWhole ? Tone.page : Tone.desk)
            .environment(\.go, Go {
                studio.goFromList($0)
                // 고른 다음부터 화살표로 위아래 스레드를 볼 수 있게
                isHere = place == .bench
            })
            .environment(\.leave, place == Studio.first(of: studio.scene.menu).list ? nil : Leave { studio.leaveList() })
            .card(isWhole)
            .padding(.trailing, isWhole ? 0 : Fit.gap / 2)
            .focusable(place == .bench)
            .focused($isHere)
            .focusEffectDisabled()
            .onKeyPress(.upArrow) { step(-1) }
            .onKeyPress(.downArrow) { step(1) }
    }

    private func step(_ by: Int) -> KeyPress.Result {
        guard place == .bench, let id = plop.threads.board.step(from: studio.thread, by: by) else { return .ignored }
        studio.go(.thread(id))
        return .handled
    }
}

/// 보고 있는 스레드를 곁에서 살핀다: 새 결과가 왔는지, 지워졌는지.
private struct Scout: View {
    let studio: Studio
    @Environment(Plop.self) private var plop

    private struct Alive: Equatable {
        let thread: Int?
        let isListed: Bool
    }

    var body: some View {
        let id = studio.thread
        let rows = plop.threads.bench.value
        let latest = id.flatMap { plop.threads.open($0).latest }
        let alive = Alive(thread: id, isListed: rows?.contains { $0.id == id } ?? false)
        Color.clear
            .onChange(of: latest, initial: true) { studio.aside.latest = latest }
            .onChange(of: alive) { old, new in
                // 방금까지 목록에 있던 것이 사라졌다. 되돌릴 수 있으니 탭은 남겨 두고 옆의 것을 보인다
                if old.thread == new.thread, old.isListed, !new.isListed, let rows { studio.skip(among: rows.map(\.id)) }
            }
            .task { await plop.threads.bench.watch() }
    }
}

private extension OpenChat {
    var latest: Aside.Latest? {
        for case .result(let finish) in items.reversed() { return Aside.Latest(thread: id, job: finish.job, show: finish.shows.first) }
        return nil
    }
}
