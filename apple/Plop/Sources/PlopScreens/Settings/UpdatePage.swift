import PlopData
import PlopDesign
import PlopStore
import SwiftUI

/// 지금 판과 새 판. Mac 은 앱이 통째로 바뀌고(`UpdateOnMac`), 다른 컴퓨터는 본체가 스스로 바꾼다.
struct UpdatePage: View {
    @Environment(Plop.self) private var plop

    var body: some View {
        SettingPage(say("업데이트")) {
            GearLoaded(plop.settings.update) { update in
                #if os(macOS)
                MacNews(update: update)
                #else
                CoreNews(update: update)
                PhoneVersion()
                #endif
                UpdateRules(update: update)
            }
        }
    }
}

/// 바뀐 점. 길면 접어 둔다.
struct UpdateNotes: View {
    let notes: String
    @State private var isOpen = false

    var body: some View {
        VStack(alignment: .leading, spacing: Space.small) {
            Text(notes).type(.sub).foregroundStyle(Tone.muted).lineLimit(isOpen ? nil : 8)
                .frame(maxWidth: .infinity, alignment: .leading).textSelection(.enabled)
            if !isOpen, notes.count > 300 || notes.split(separator: "\n", omittingEmptySubsequences: false).count > 8 {
                GlassButton(say("모두 보기"), size: .small) { isOpen = true }
            }
        }
        .padding(.horizontal, Space.card)
        .padding(.vertical, Space.medium)
    }
}

#if os(macOS)
/// 앱의 새 판. 이것을 보는 손(`Updater`)을 앱이 아직 주지 않으면 지금 판만 보인다.
private struct MacNews: View {
    let update: Update

    var body: some View {
        SettingGroup(say("지금 쓰는 판"), hint: update.line) {
            Row(say("plop 앱")) {} tail: { Text(Bundle.main.version).type(.sub).foregroundStyle(Tone.faint) }
        }
        .here("now")
    }
}
#else
/// 이어 둔 컴퓨터의 새 판. 폰에서도 올릴 수 있다.
private struct CoreNews: View {
    let update: Update
    @State private var isAsking = false
    @Environment(Plop.self) private var plop

    var body: some View {
        SettingGroup(say("컴퓨터의 plop"), hint: update.error ?? update.line) {
            LongRow(isNew ? say("새 판이 나왔어요") : say("가장 새 판이에요"), line) {
                if update.isBusy {
                    PlopDesign.Mark.running
                } else if update.canUpdate, isNew {
                    GlassButton(say("올리기"), nil, .main, size: .small) { plop.update(.apply) }
                } else {
                    GlassButton(say("확인하기"), size: .small) { plop.update(.check) }
                }
            }
            if isNew, let notes = update.notes { UpdateNotes(notes: notes) }
            if update.canUndo {
                LongRow(say("앞 판으로 되돌리기"), say("새 판이 이상할 때만 써요. 기록은 그대로예요")) {
                    GlassButton(say("되돌리기"), size: .small) { isAsking = true }.disabled(update.isBusy)
                }
                .confirm($isAsking, say("컴퓨터의 plop 이 앞 판으로 다시 켜져요"), yes: say("되돌리기")) { plop.update(.undo) }
            }
        }
        .here("now")
    }

    private var isNew: Bool { update.latest != nil && update.latest != update.current }
    private var line: String? {
        update.current.map { now in isNew ? say("지금 판 \(now) · 새 판 \(update.latest ?? "")") : say("지금 판 \(now)") }
    }
}

private struct PhoneVersion: View {
    var body: some View {
        SettingGroup(say("이 폰의 plop"), hint: say("폰의 앱은 TestFlight 나 App Store 에서 올라가요.")) {
            Row(say("plop 앱")) {} tail: { Text(Bundle.main.version).type(.sub).foregroundStyle(Tone.faint) }
        }
    }
}
#endif

private struct UpdateRules: View {
    let update: Update
    @Environment(Plop.self) private var plop

    var body: some View {
        SettingGroup {
            LongRow(say("밤에 저절로 올리기"), update.plan ?? say("쓰지 않는 새벽에, 하는 일이 없을 때만 올려요")) {
                Knob(say("밤에 저절로 올리기"), Binding { update.isAuto } set: { plop.set(autoUpdate: $0) })
            }
            LongRow(say("미리 보기 판도 받기"), say("새 기능을 먼저 써 볼 수 있지만 덜 다듬어졌어요")) {
                Knob(say("미리 보기 판도 받기"), Binding { update.isBeta } set: { plop.set(betaUpdate: $0) })
            }
        }
        .here("auto")
    }
}

extension Bundle {
    /// 앱의 판. "3.1.0"
    var version: String { object(forInfoDictionaryKey: "CFBundleShortVersionString") as? String ?? "–" }
}

nonisolated extension SettingItem {
    static var update: [SettingItem] {
        [
            SettingItem(.update, at: "now", say("업데이트"), say("새 버전 판 올리기 되돌리기 확인")),
            SettingItem(.update, at: "auto", say("밤에 저절로 올리기"), say("자동 업데이트 베타 미리 보기")),
        ]
    }
}
