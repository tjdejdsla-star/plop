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

/// 살펴보기 칸의 결과. 웹 화면과 그림은 고른 기기만 한 틀에 담아 옅은 바탕 위에 띄운다.
extension ShowView {
    func beside(_ line: LeafFoot) -> some View {
        let origin = plop.origin(of: first), job = origin?.job ?? show.job
        return VStack(spacing: 0) {
            Group {
                if isWeb || isPicture {
                    Devices(show: show, device: device, isComparing: isComparing, isPointing: isPointing, fit: $fit) { spot in point(on: device, spot, job) }
                } else {
                    stage(origin)
                }
            }
            .frame(maxWidth: .infinity, maxHeight: .infinity)
            .bottomBar { if links { foot(origin) } }
            .background(isWriting ? Tone.page : Tone.inset)
            .onGeometryChange(for: CGFloat.self, of: \.size.width) { wide = $0 }
            FootLine(foot: line) {
                if isWeb || isPicture { sizes } else { Text(line.words).foregroundStyle(Tone.muted) }
            } tail: {
                if isWeb || isPicture, job != nil {
                    Button { isPointing.toggle() } label: {
                        HStack(spacing: 5) {
                            Glyph(.point, 12)
                            Text(isPointing ? say("취소") : say("위치 표시"))
                        }
                        .padding(6)
                    }
                    .buttonStyle(DeskStyle(chosen: isPointing))
                }
                if show.before != nil, show.after != nil {
                    Button { isComparing.toggle() } label: { Text(say("전후 비교")).padding(6) }.buttonStyle(DeskStyle(chosen: isComparing))
                }
                turns(origin)
                if Novel.foot.isIn {
                    DeskButton(.share, say("저장하거나 보내기"), size: 13, side: 25) { Task { await Sender.send(show, plop) } }
                    let groups = menu(origin, points: false)
                    if !groups.isEmpty { DeskMenu(.dots, say("더 보기"), size: 13, side: 25) { groups }.fixedSize() }
                }
            }
        }
    }

    private var isPicture: Bool { show.kind == .image || show.kind == .pair }
    private var isWriting: Bool { show.kind == .doc || show.media?.isWriting == true }

    /// "1 / 4". 누르면 다음 그림.
    @ViewBuilder private func turns(_ origin: Outcome?) -> some View {
        let all = album(origin)
        if all.count > 1, let place = all.firstIndex(where: { $0.id == show.id }) {
            Button { turned = all[(place + 1) % all.count] } label: { Text(verbatim: "\(place + 1) / \(all.count)").monospacedDigit().padding(6) }
                .buttonStyle(DeskStyle())
                .accessibilityHint(say("다음 그림"))
        }
    }

    @ViewBuilder private var sizes: some View {
        Menu {
            Picker(say("화면 크기"), selection: $device) {
                ForEach(ShowDevice.allCases, id: \.self) { kind in Text(verbatim: "\(kind.name)   \(kind.words)").tag(kind) }
            }
            .pickerStyle(.inline)
        } label: {
            HStack(spacing: 5) {
                Text(device.name)
                Image(systemName: "chevron.down").font(.system(size: 9))
            }
        }
        .menuStyle(.borderlessButton)
        .menuIndicator(.hidden)
        .fixedSize()
        // 넓은 칸에서만 크기를 적는다
        if wide > 450 { Text(verbatim: "\(device.words) · \(Int((fit * 100).rounded()))%").monospacedDigit().foregroundStyle(Tone.faint).fixedSize() }
    }

    /// 짚은 자리를 쓰는 칸에 적어 준다. 무엇을 바꿀지는 사람이 이어 쓴다.
    private func point(on device: ShowDevice, _ spot: UnitPoint, _ job: Int?) {
        guard let job else { return }
        isPointing = false
        let x = Int((spot.x * device.size.width).rounded()), y = Int((spot.y * device.size.height).rounded())
        jot(say("작업 #\(job)") + " · \(device.name) \(device.words) · " + say("왼쪽 위에서 (\(x), \(y))") + "\n", about: plop.work.page(job: job).value?.thread)
    }
}

/// 고른 기기의 크기로 칸에 맞게 줄인 한 장. 견줄 때는 앞뒤 두 장을 나란히.
private struct Devices: View {
    let show: Show
    let device: ShowDevice
    let isComparing: Bool
    let isPointing: Bool
    @Binding var fit: CGFloat
    let point: (UnitPoint) -> Void

    var body: some View {
        GeometryReader { space in
            let both = isComparing && show.before != nil && show.after != nil
            let room = CGSize(width: max(100, (space.size.width - (both ? 48 : 30)) / (both ? 2 : 1)), height: max(100, space.size.height - (both ? 70 : 42)))
            let now = min(room.width / device.size.width, room.height / device.size.height, 1.4)
            let size = CGSize(width: (device.size.width * now).rounded(.down), height: (device.size.height * now).rounded(.down))
            HStack(spacing: 16) {
                if both, let before = show.before { titled(say("수정 전")) { picture(before, size, say("수정 전")) } }
                titled(both ? say("수정 후") : nil) { front(size, now).overlay { if isPointing { target(size) } } }
            }
            .frame(width: space.size.width, height: space.size.height)
            .onChange(of: now, initial: true) { fit = $1 }
        }
    }

    private func titled(_ words: String?, @ViewBuilder _ face: () -> some View) -> some View {
        VStack(spacing: 9) {
            if let words { Text(words).type(12.5).foregroundStyle(Tone.muted) }
            face()
        }
    }

    @ViewBuilder private func front(_ size: CGSize, _ now: CGFloat) -> some View {
        if show.kind == .page, let media = show.media {
            WebStage(media: media, isWide: false, device: device.size)
                .frame(width: size.width, height: size.height)
                .clipShape(RoundedRectangle(cornerRadius: min(22, now * 24), style: .continuous))
                .shadow(color: .black.opacity(0.14), radius: 12, y: 3)
        } else if let media = show.after ?? show.media ?? show.thumb {
            picture(media, size, show.after == nil ? show.title : say("수정 후"))
        }
    }

    private func picture(_ media: Media, _ size: CGSize, _ words: String) -> some View {
        Photo(media.path, width: size.width, height: size.height, fit: .fit, radius: 6, words: words).shadow(color: .black.opacity(0.14), radius: 12, y: 3)
    }

    private func target(_ size: CGSize) -> some View {
        Rectangle().fill(Color.accentColor.opacity(0.055)).contentShape(Rectangle())
            .onTapGesture(coordinateSpace: .local) { point(UnitPoint(x: $0.x / size.width, y: $0.y / size.height)) }
            .pointerStyle(.rectSelection)
            .accessibilityLabel(say("고칠 곳을 눌러 주세요"))
    }
}
#endif
