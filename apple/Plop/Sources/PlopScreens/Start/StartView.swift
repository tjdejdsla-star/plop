#if os(iOS)
import PlopDesign
import PlopStore
import PlopWater
import SwiftUI

/// 이어 둔 컴퓨터가 없을 때의 화면: 물방울이 먼저, 그다음 잇기.
///
///     StartView { tour = … }      // "먼저 둘러보기"를 눌렀을 때
public struct StartView: View {
    private enum Scene { case hello, get, pair }

    private let tour: () -> Void
    @State private var scene: Scene
    @State private var water = WaterDirector()
    @Environment(Pairer.self) private var pairer

    public init(tour: @escaping () -> Void) {
        self.tour = tour
        #if DEBUG
        _scene = State(initialValue: Trial.start == "get" ? .get : Trial.start == nil || Trial.start == "hello" ? .hello : .pair)
        #else
        _scene = State(initialValue: .hello)
        #endif
    }

    public var body: some View {
        ZStack {
            switch scene {
            case .hello: hello
            case .get: GetView { scene = .pair } back: { scene = .hello }
            case .pair: pair
            }
        }
        .transition(.opacity)
        .animation(Move.small, value: scene)
        .background(Tone.page)
        // 카메라 앱이나 링크로 QR 을 열고 들어오면 인사를 건너뛴다
        .onChange(of: pairer.step, initial: true) { if pairer.step != .find { scene = .pair } }
        // 내 계정의 컴퓨터가 여럿이면 고르게 한다. 하나면 저절로 이어진다
        .onChange(of: pairer.mine.count) { if pairer.mine.count > 1 { scene = .pair } }
    }

    private var hello: some View {
        WaterStage(water) {
            StartScene(say("맡기면 해 두는 plop"), sub: say("할 일을 한 줄 적으면 내 컴퓨터의 AI 가 하고, 고를 것이 생기면 물어봐요")) {
                WaterHome().padding(.bottom, Space.huge)
            } acts: {
                GlassButton(say("컴퓨터 잇기"), .mac, .main, size: .big, wide: true) { scene = .pair }
                Halves {
                    GlassButton(say("먼저 둘러보기"), size: .big, wide: true, action: tour)
                    GlassButton(say("plop 받기"), size: .big, wide: true) { scene = .get }
                }
            }
        }
        .onAppear {
            (water.sound, water.touches) = (Taste.sound(), Taste.touches)
            water.appear()
        }
        .onDisappear { water.leave() }
    }

    private var pair: some View {
        PairFlow(pairer: pairer)
            .overlay(alignment: .topLeading) {
                if pairer.step == .find {
                    GlassButton(.back, say("뒤로")) { scene = .hello }.padding(.horizontal, Space.large)
                }
            }
    }
}

/// 컴퓨터에 plop 이 아직 없을 때: 어디서 받아 무엇을 여는지.
private struct GetView: View {
    let next: () -> Void
    let back: () -> Void

    var body: some View {
        StartScene(say("컴퓨터에 plop 을 켜 주세요"), sub: say("일은 컴퓨터가 하고, 폰은 맡기고 답하는 자리예요")) {
            StartMark(.mac)
        } middle: {
            Card {
                VStack(alignment: .leading, spacing: Space.large) {
                    step(1, Site.home.map { say("컴퓨터에서 \($0.host() ?? "") 을 열어 받아요") } ?? say("컴퓨터에 plop 을 받아 깔아요"))
                    step(2, say("plop 을 열고 설정 › 기기로 가요"))
                    step(3, say("보이는 QR 을 이 폰으로 찍어요"))
                }
                .frame(maxWidth: .infinity, alignment: .leading)
            }
        } acts: {
            GlassButton(say("QR 찍으러 가기"), .camera, .main, size: .big, wide: true, action: next)
            // AirDrop 이나 메시지로 컴퓨터에 보낸다
            if let home = Site.home { GlassButton(say("받는 주소를 컴퓨터로 보내기"), .share, size: .big, wide: true) { Sender.offer(home) } }
        }
        .overlay(alignment: .topLeading) { GlassButton(.back, say("뒤로"), action: back).padding(.horizontal, Space.large) }
    }

    private func step(_ number: Int, _ words: String) -> some View {
        HStack(alignment: .firstTextBaseline, spacing: Space.medium) {
            Text(number, format: .number).type(.row, .semibold).foregroundStyle(Tone.faint).monospacedDigit()
            Text(words).type(.row).foregroundStyle(Tone.text).fixedSize(horizontal: false, vertical: true)
        }
    }
}
#endif
