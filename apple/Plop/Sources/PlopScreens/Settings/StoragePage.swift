import PlopData
import PlopDesign
import PlopStore
import SwiftUI

/// 무엇이 얼마나 쓰는지, 백업, 옛 plop 에서 가져오기.
struct StoragePage: View {
    @Environment(Plop.self) private var plop

    var body: some View {
        SettingPage(say("저장 공간")) {
            GearLoaded(plop.gear.storage) { storage in
                DiskGroup(storage: storage)
                SpaceGroup(storage: storage)
            }
            BackupGroup()
            #if os(macOS)
            VStack(alignment: .leading, spacing: Space.small) {
                SectionHead(say("옛 plop 에서 가져오기")).padding(.horizontal, Space.card)
                MovingCard()
            }
            .here("moving")
            #endif
        }
    }
}

private struct DiskGroup: View {
    let storage: Storage

    var body: some View {
        SettingGroup(say("이 컴퓨터")) {
            VStack(alignment: .leading, spacing: Space.small) {
                HStack(alignment: .firstTextBaseline) {
                    Text(say("\(storage.free.asSize) 남았어요")).type(.row).foregroundStyle(Tone.text)
                    Spacer(minLength: Space.small)
                    Text(say("모두 \(storage.total.asSize)")).type(.sub).foregroundStyle(Tone.faint)
                }
                ShareBar(storage.used)
                if storage.used > 0.95 { Hint(say("자리가 얼마 남지 않았어요. 모자라면 일이 도중에 멈춰요."), .info) }
            }
            .padding(.horizontal, Space.card)
            .padding(.vertical, Space.medium)
            .accessibilityElement(children: .combine)
        }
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
