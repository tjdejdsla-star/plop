#if os(macOS)
import PlopData
import PlopDesign
import PlopStore
import SwiftUI

/// 웹 화면을 어느 크기로 볼지.
enum ShowDevice: CaseIterable {
    case phone, tablet, computer

    var name: String {
        switch self {
        case .phone: say("휴대폰")
        case .tablet: say("태블릿")
        case .computer: say("데스크톱")
        }
    }

    var size: CGSize {
        switch self {
        case .phone: CGSize(width: 390, height: 844)
        case .tablet: CGSize(width: 820, height: 1180)
        case .computer: CGSize(width: 1440, height: 900)
        }
    }

    var words: String { "\(Int(size.width)) × \(Int(size.height))" }
}

/// 살펴보기 칸의 결과. 웹 화면은 고른 기기만 한 틀에 담아 옅은 바탕 위에 띄운다.
extension ShowView {
    func beside(_ line: LeafFoot) -> some View {
        let origin = plop.origin(of: first), isWeb = show.kind == .page && show.media?.isWriting == false
        return VStack(spacing: 0) {
            Group {
                if isWeb, let media = show.media {
                    OnDevice(device: device, isRound: true) { WebStage(media: media, isWide: false, device: device.size) }
                } else if isPicture {
                    OnDevice(device: device, isRound: false) { stage(origin, margin: 0) }
                } else {
                    stage(origin)
                }
            }
            .frame(maxWidth: .infinity, maxHeight: .infinity)
            .bottomBar { foot(origin) }
            .background(isWriting ? Tone.page : Tone.inset)
            .onGeometryChange(for: CGFloat.self, of: \.size.width) { wide = $0 }
            FootLine(foot: line) {
                if isWeb || isPicture { sizes } else { Text(line.words).foregroundStyle(Tone.muted) }
            } tail: {
                if show.kind == .image || show.kind == .pair, origin?.job ?? show.job != nil {
                    Button { isPointing.toggle() } label: {
                        HStack(spacing: 5) {
                            Glyph(.point, 12)
                            Text(isPointing ? say("취소") : say("위치 표시"))
                        }
                        .padding(6)
                    }
                    .buttonStyle(DeskStyle(chosen: isPointing))
                }
                if Novel.desk.isIn {
                    DeskButton(.share, say("다른 앱으로 보내기"), size: 13, side: 25) { Task { await Sender.send(show, plop) } }
                    let groups = menu(origin)
                    if !groups.isEmpty { DeskMenu(.dots, say("더 보기"), size: 13, side: 25) { groups }.fixedSize() }
                }
            }
        }
    }

    private var isPicture: Bool { show.kind == .image || show.kind == .pair }
    private var isWriting: Bool { show.kind == .doc || show.media?.isWriting == true }

    @ViewBuilder private var sizes: some View {
        DeskMenu(say("화면 크기")) {
            [ShowDevice.allCases.map { kind in MenuItem("\(kind.name)   \(kind.words)", chosen: device == kind) { device = kind } }]
        } face: {
            HStack(spacing: 8) {
                Glyph(.down, 11, .medium)
                Text(device.name).fontWeight(.medium)
            }
            .foregroundStyle(Tone.strong)
            .padding(.horizontal, 4)
            .frame(height: 25)
        }
        .fixedSize()
        // 넓은 칸에서만 크기를 적는다
        if wide > 450 { Text(device.words).monospacedDigit().foregroundStyle(Tone.faint).fixedSize() }
    }
}

/// 고른 기기의 크기로 칸에 맞게 줄인 한 장.
private struct OnDevice<Content: View>: View {
    let device: ShowDevice
    let isRound: Bool
    @ViewBuilder let content: Content

    var body: some View {
        GeometryReader { space in
            let size = device.size
            let fit = min(max(100, space.size.width - 30) / size.width, max(100, space.size.height - 42) / size.height, 1.4)
            content
                .frame(width: (size.width * fit).rounded(.down), height: (size.height * fit).rounded(.down))
                .clipShape(RoundedRectangle(cornerRadius: isRound ? min(22, fit * 24) : 6, style: .continuous))
                .shadow(color: .black.opacity(0.14), radius: 12, y: 3)
                .frame(width: space.size.width, height: space.size.height)
        }
    }
}
#endif
