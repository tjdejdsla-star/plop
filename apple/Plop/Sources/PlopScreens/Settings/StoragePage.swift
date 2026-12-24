import PlopData
import PlopDesign
import PlopStore
import SwiftUI

/// 남은 공간과 정리. 무엇이 얼마나 쓰는지, 백업, 옛 plop 에서 가져오기는 더 보기 안에 있다.
struct StoragePage: View {
    /// 컴퓨터를 치우는 프로그램. 있으면 서비스가 아니라 여기에 보인다.
    static let tidy = "tidy"
    @Environment(Plop.self) private var plop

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
                    if let tidy = plop.gear.services.value?.first(where: { $0.id == Self.tidy }) { TidyRow(service: tidy) }
                }
                if Novel.folds.isIn {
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
        }
        .task { await plop.gear.services.watch() }
    }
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
    @State private var isOpen = false
    @Environment(Plop.self) private var plop

    var body: some View {
        Row(say("Mac 정리"), action: { isOpen.toggle() }) { EmptyView() } tail: {
            HStack(spacing: 5) {
                Text(service.busy == nil ? say("정리") : say("정리하는 중")).type(pick(.sub, .value)).foregroundStyle(pick(Tone.muted, Tone.faint))
                Glyph(pick(.down, .choose), pick(9, 10), .semibold).foregroundStyle(pick(Tone.faint, Tone.trace))
            }
            .popup($isOpen) {
                MenuList(service.acts.map { act in MenuItem(act.name, again: act.asks ? say("한 번 더 누르면 해요") : nil) { plop.press(service: service, act) } })
            }
        }
        .disabled(service.busy != nil)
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
