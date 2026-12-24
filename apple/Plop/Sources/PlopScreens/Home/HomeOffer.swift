import PlopDesign
import PlopStore
import SwiftUI

/// 방금 보낸 말이 간 곳을 바꾸는 작은 유리 단추. 일의 줄이나 답 아래에 잠깐 놓인다.
struct OfferButton: View {
    let offer: Offer
    let plop: Plop

    var body: some View {
        Button {
            plop.take(offer)
        } label: {
            Text(words)
                .type(.tag, .semibold)
                .foregroundStyle(Tone.strong)
                .lineLimit(1)
                .padding(.horizontal, 11)
                .frame(height: 26)
                .glass(Capsule())
                .padding(.vertical, 9)
                .padding(.leading, 10)
                .contentShape(Rectangle())
        }
        .buttonStyle(OfferPress(scale: 0.95) { plop.sorting.isHeld = $0 })
        .keepsKeys()
        .accessibilityLabel(words)
    }

    private var words: String { if case .answer = offer.turn { say("바로 답 듣기") } else { say("일로 맡기기") } }
}

/// 그 줄이나 답이 화면에 없을 때 쓰는 칸 위에 뜨는 알약: 어디로 갔는지와 바꾸기.
struct OfferPill: View {
    let plop: Plop

    var body: some View {
        let offer = plop.sorting.isSeated ? nil : plop.sorting.offer
        ZStack {
            if let offer { pill(offer).transition(.opacity.combined(with: .scale(scale: 0.92)).combined(with: .offset(y: 10))) }
        }
        .animation(HomeOffer.spring, value: offer)
        .allowsHitTesting(offer != nil)
    }

    private func pill(_ offer: Offer) -> some View {
        let isWork = if case .answer = offer.turn { true } else { false }
        let went = isWork ? say("일로 맡겼어요") : say("바로 답할게요"), turn = isWork ? say("대화로 바꾸기") : say("일로 맡기기")
        return Button {
            plop.take(offer)
        } label: {
            HStack(spacing: 10) {
                Text(went).foregroundStyle(Tone.faint)
                Rectangle().fill(Tone.line).frame(width: 1, height: 14)
                Text(turn).fontWeight(.semibold).foregroundStyle(Tone.strong)
            }
            .type(.sub)
            .lineLimit(1)
            .padding(.horizontal, 18)
            .frame(height: 42)
            .glass(Capsule(), interactive: true)
            .contentShape(Capsule())
        }
        .buttonStyle(OfferPress(scale: 0.96) { plop.sorting.isHeld = $0 })
        .keepsKeys()
        .shadow(color: .black.opacity(0.08), radius: 12, y: 6)
        .accessibilityLabel("\(went), \(turn)")
    }
}

enum HomeOffer {
    static let spring = Animation.spring(response: 0.4, dampingFraction: 0.82)
}

private struct OfferPress: ButtonStyle {
    let scale: CGFloat
    let held: (Bool) -> Void

    func makeBody(configuration: Configuration) -> some View {
        configuration.label
            .scaleEffect(configuration.isPressed ? scale : 1)
            .animation(.spring(response: 0.3, dampingFraction: 0.62), value: configuration.isPressed)
            .onChange(of: configuration.isPressed) { held($1) }
    }
}

extension View {
    /// 이 일로 갔다고 알리는 동안 줄의 오른쪽에 "바로 답 듣기"가 놓인다. 긴 제목의 끝은 바탕색으로 덮는다.
    func offers(job: Int?, _ plop: Plop) -> some View { modifier(JobOffer(job: job, plop: plop)) }
}

private struct JobOffer: ViewModifier {
    let job: Int?
    let plop: Plop

    func body(content: Content) -> some View {
        let offer = plop.sorting.offer.flatMap { offer in job.map { offer.turn == .answer(job: $0) } == true ? offer : nil }
        content
            .overlay(alignment: .trailing) {
                ZStack(alignment: .trailing) {
                    if let offer {
                        LinearGradient(stops: [.init(color: Tone.page.opacity(0), location: 0), .init(color: Tone.page, location: 0.3)], startPoint: .leading, endPoint: .trailing)
                            .frame(width: 132)
                            .allowsHitTesting(false)
                            .transition(.opacity)
                        OfferButton(offer: offer, plop: plop).transition(.opacity.combined(with: .scale(scale: 0.92, anchor: .trailing)))
                    }
                }
                .frame(maxHeight: .infinity)
            }
            .animation(HomeOffer.spring, value: offer)
    }
}
