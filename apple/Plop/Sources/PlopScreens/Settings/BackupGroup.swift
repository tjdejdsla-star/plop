import PlopData
import PlopDesign
import PlopStore
import SwiftUI

#if os(macOS)
import AppKit
#endif

/// 백업: 하기, 되살리기, 다른 곳에 두기. 되살리기는 기록이 통째로 바뀌어 컴퓨터 앞에서만 한다.
struct BackupGroup: View {
    @State private var showsAll = false
    @Environment(Plop.self) private var plop
    @Environment(\.macHand) private var hand

    var body: some View {
        Group {
            if let shelf = plop.gear.backups.value {
                SettingGroup(say("백업"), hint: say("날마다 하나씩 저절로 만들고, \(shelf.keep)개까지 둬요. 스레드와 메모와 설정이 들어 있어요.")) {
                    if shelf.isWaiting { waiting }
                    if shelf.all.isEmpty { Row(say("아직 없어요")) }
                    ForEach(shelf.all.prefix(showsAll ? shelf.all.count : 3)) { BackupLine(backup: $0) }
                    if shelf.all.count > 3, !showsAll { Row(say("\(shelf.all.count - 3)개 더 보기"), action: { showsAll = true }) }
                } tail: {
                    if shelf.isBusy { PlopDesign.Mark.running } else { GlassButton(say("지금 백업하기"), size: .small) { plop.makeBackup() } }
                }
                .here("backup")
                .task(id: shelf.isBusy) {
                    while shelf.isBusy, !Task.isCancelled {
                        try? await Task.sleep(for: .seconds(2))
                        await plop.gear.backups.reload()
                    }
                }
            } else {
                Rows { SkeletonRows(2) }
            }
        }
        .task { await plop.gear.backups.watch() }
        .onAppear { plop.gear.backups.expire() }
    }

    private var waiting: some View {
        LongRow(say("다시 켜면 되살려요"), say("그때까지는 지금 기록을 그대로 써요. 되살리기 전의 기록도 백업으로 남겨요.")) {
            HStack(spacing: Space.small) {
                GlassButton(say("그만두기"), size: .small) { plop.cancelRestore() }
                if let restart = hand.restart {
                    GlassButton(say("다시 켜기"), nil, .main, size: .small) {
                        Task {
                            _ = await restart()
                            plop.gear.backups.refresh()
                        }
                    }
                }
            }
        }
    }
}

private struct BackupLine: View {
    let backup: Backup
    @State private var isBusy = false
    @Environment(Plop.self) private var plop

    var body: some View {
        LongRow(title, [backup.why, backup.bytes.asSize].compactMap(\.self).joined(separator: " · ")) {
            if isBusy { PlopDesign.Mark.running }
            #if os(macOS)
            RowMenu(say("\(title) 더 보기")) {
                [[
                    MenuItem(say("다른 곳에 저장"), .share) { save() },
                    MenuItem(say("이 백업으로 되살리기"), .history, again: say("그 뒤의 기록은 사라져요")) { restore() },
                ]]
            }
            #endif
        }
    }

    private var title: String { backup.made.map { "\(Moment.day($0)) \($0.formatted(date: .omitted, time: .shortened))" } ?? backup.name }

    private func restore() {
        isBusy = true
        Task {
            _ = await plop.restore(backup: backup)
            isBusy = false
        }
    }

    #if os(macOS)
    private func save() {
        let panel = NSSavePanel()
        panel.nameFieldStringValue = backup.name
        guard panel.runModal() == .OK, let place = panel.url else { return }
        isBusy = true
        Task {
            defer { isBusy = false }
            guard let file = await plop.file(of: backup) else { return }
            do {
                if FileManager.default.fileExists(atPath: place.path) { try FileManager.default.removeItem(at: place) }
                try FileManager.default.copyItem(at: file, to: place)
                plop.remark(say("저장했어요"))
            } catch {
                plop.remark(say("저장하지 못했어요"))
            }
        }
    }
    #endif
}
