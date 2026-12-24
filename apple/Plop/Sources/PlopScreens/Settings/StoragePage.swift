import PlopData
import PlopDesign
import PlopStore
import SwiftUI

/// 남은 공간과 정리. 무엇이 얼마나 쓰는지, 백업, 옛 plop 에서 가져오기는 더 보기 안에 있다.
struct StoragePage: View {
    /// 컴퓨터를 치우는 프로그램. 있으면 서비스가 아니라 여기에 보인다.
    static let tidy = "tidy"
    @Environment(Plop.self) private var plop
    @Environment(\.ask) private var ask
    @State private var asked: Service.Act?

    var body: some View {
        SettingPage(Place.Setting.storage.title) {
            GearLoaded(plop.gear.storage) { storage in
                SettingGroup {
                    DiskRow(storage: storage)
                    if let free = storage.memoryFree, free < 0.15 {
                        Row(say("메모리")) { EmptyView() } tail: {
                            Text(free < 0.06 ? say("아주 빠듯해요") : say("빠듯해요")).type(pick(.sub, .value), pick(.medium, .semibold)).foregroundStyle(Tone.strong)
                        }
                    }
                    if let tidy { TidyRow(service: tidy, press: press) }
                }
                #if os(macOS)
                if let asked {
                    AskBox(asked.question, asked.about, yes: asked.yes) { send(asked) } no: { self.asked = nil }.padding(.top, 10 - SettingGap.between)
                }
                #endif
                SettingFold(holding: Taste.isMac ? ["parts", "backup", "moving"] : ["parts", "backup"]) {
                    SpaceGroup(storage: storage)
                    BackupGroup()
                #if os(macOS)
                    VStack(alignment: .leading, spacing: 0) {
                        SettingHead(say("옛 plop 에서 가져오기"))
                        MovingCard()
                    }
                    .here("moving")
                #endif
                }
            }
        }
        .task { await plop.gear.services.watch() }
    }

    private var tidy: Service? { plop.gear.services.value?.first { $0.id == Self.tidy } }

    /// 가벼운 정리는 바로 하고, 나머지는 한 번 묻는다. Mac 은 묶음 아래에서, 아이폰은 가운데 창으로.
    private func press(_ act: Service.Act) {
        if act.id == "now" {
            plop.tell(say("정리를 시작했어요"))
            send(act)
        } else if isMac {
            withAnimation(Move.small) { asked = act }
        } else {
            ask(act.question, act.about, yes: act.yes) { send(act) }
        }
    }

    private func send(_ act: Service.Act) {
        asked = nil
        if let tidy { plop.press(service: tidy, act) }
    }
}

private extension Service.Act {
    var title: String {
        switch id {
        case "now": say("지금 정리")
        case "all": say("전부 정리")
        case "back": say("마지막 것 되돌리기")
        default: name
        }
    }
    var question: String { id == "back" ? say("되돌릴까요?") : id == "all" ? say("전부 정리할까요?") : say("\(name) 할까요?") }
    var about: String? {
        switch id {
        case "all": Taste.isMac ? say("옮긴 파일은 되돌릴 수 있어요.") : say("쉬고 있는 프로그램과 캐시까지 치워요. 옮긴 파일은 되돌릴 수 있어요.")
        case "back": Taste.isMac ? nil : say("옮겨 둔 파일을 제자리로 돌려놓아요.")
        default: nil
        }
    }
    var yes: String { id == "back" ? say("되돌리기") : id == "all" ? say("정리") : say("실행") }
}

private struct DiskRow: View {
    let storage: Storage

    var body: some View {
        VStack(alignment: .leading, spacing: pick(8, 10)) {
            HStack(alignment: .firstTextBaseline) {
                Text(say("디스크")).type(.row, pick(.medium, .regular)).foregroundStyle(Tone.text)
                Spacer(minLength: Space.small)
                Text(say("\(storage.free.asDisk) 남음")).type(pick(.sub, .value)).foregroundStyle(pick(Tone.muted, Tone.faint)).monospacedDigit()
            }
            ShareBar(storage.used)
        }
        .padding(.horizontal, Space.row)
        .padding(.vertical, pick(13, 15))
        .accessibilityElement(children: .combine)
        .accessibilityValue(storage.used.formatted(.percent.precision(.fractionLength(0))))
    }
}

/// 컴퓨터를 치우는 줄. 누르면 할 수 있는 정리가 나온다.
private struct TidyRow: View {
    let service: Service
    let press: (Service.Act) -> Void

    var body: some View {
        Row(say("Mac 정리")) { EmptyView() } tail: {
            Menu {
                ForEach(service.acts) { act in Button(act.title) { press(act) } }
            } label: {
                HStack(spacing: pick(5, 4)) {
                    Text(service.busy == nil ? say("정리") : say("정리하는 중")).type(pick(.sub, .value)).foregroundStyle(pick(Tone.muted, Tone.faint)).lineLimit(1)
                    Glyph(.choose, pick(9, 10), .semibold).foregroundStyle(pick(Tone.faint, Tone.trace))
                }
                .contentShape(Rectangle())
            }
            .menuIndicator(.hidden)
            .buttonStyle(.plain)
            .fixedSize()
        }
        .disabled(service.busy != nil)
        .help(isMac ? service.note ?? "" : "")
    }
}

/// plop 이 쓰는 것들.
private struct SpaceGroup: View {
    let storage: Storage
    @State private var isAsking = false
    @State private var isCleaning = false
    @Environment(Plop.self) private var plop

    var body: some View {
        SettingGroup(say("plop 이 쓰는 것")) {
            ForEach(storage.parts) { part in
                LongRow(part.name, part.about) {
                    HStack(spacing: Space.small) {
                        Text(part.bytes.asSize).type(.sub).foregroundStyle(Tone.faint).monospacedDigit()
                        if part.canClear, part.bytes > 0 {
                            GlassButton(say("비우기"), size: .small) { plop.clear(part) }.accessibilityLabel(say("\(part.name) 비우기"))
                        }
                    }
                }
            }
            if let sites = plop.gear.sites.value, sites.count > 0 { places(sites) }
        }
        .here("parts")
        .task { await plop.gear.sites.watch() }
        .onAppear { plop.gear.sites.expire() }
    }

    private func places(_ sites: SiteSpace) -> some View {
        LongRow(say("일마다의 작업 자리"), sites.old > 0 ? say("\(sites.count)곳 가운데 \(sites.old)곳은 사흘 넘게 안 썼어요") : say("\(sites.count)곳 모두 요즘 쓴 것이에요")) {
            HStack(spacing: Space.small) {
                Text(sites.bytes > 0 ? sites.bytes.asSize : say("10MB 미만")).type(.sub).foregroundStyle(Tone.faint).monospacedDigit()
                if isCleaning { PlopDesign.Mark.running } else if sites.old > 0 { GlassButton(say("치우기"), size: .small) { isAsking = true } }
            }
        }
        .confirm($isAsking, say("합치지 않은 것은 남기고, 다 쓴 자리만 치워요"), yes: say("치우기")) {
            isCleaning = true
            Task {
                _ = await plop.cleanSites()
                isCleaning = false
            }
        }
    }
}

nonisolated extension SettingItem {
    static var storage: [SettingItem] {
        let both = [
            SettingItem(.storage, at: "parts", say("저장 공간"), say("디스크 용량 정리 비우기 캐시 남은 공간")),
            SettingItem(.storage, at: "backup", say("백업"), say("되살리기 복원 내보내기 자동 백업")),
        ]
        #if os(macOS)
        return both + [SettingItem(.storage, at: "moving", say("옛 plop 에서 가져오기"), say("옮기기 이사 가져오기 이전 기록"))]
        #else
        return both
        #endif
    }
}
