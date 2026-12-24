import PlopDesign
import PlopStore
import SwiftUI

/// 서랍의 큰 자리들. 자주 가는 둘만 보이고 나머지는 "더 보기"에 접혀 있다.
struct DrawerMenu: View {
    let isShown: Bool
    let lead: String?
    @State private var isOpen = false
    /// 처음 펼칠 때 멈칫하지 않게, 서랍이 다 열린 뒤 접힌 채로 미리 놓는다.
    @State private var isBuilt = false
    @AppStorage("drawer.project") private var project = ""
    @Environment(\.stand) private var stand
    @Environment(\.accessibilityReduceMotion) private var isCalm

    init(isShown: Bool, lead: String?) {
        (self.isShown, self.lead) = (isShown, lead)
        #if DEBUG
        (_isOpen, _isBuilt) = (State(initialValue: Trial.showsMore), State(initialValue: Trial.showsMore))
        #endif
    }

    var body: some View {
        DrawerRow(say("프로젝트"), .project) { stand(.projects) }
        DrawerRow(say("작업실"), .work) { stand(.bench) }
        VStack(alignment: .leading, spacing: 0) {
            more
            VStack(alignment: .leading, spacing: 0) { if isBuilt { DrawerMore() } }
                .fixedSize(horizontal: false, vertical: true)
                .frame(maxWidth: .infinity, alignment: .leading)
                .frame(height: isOpen ? nil : 0, alignment: .top)
                .clipped()
                .allowsHitTesting(isOpen)
                .accessibilityHidden(!isOpen)
        }
        .lively(isOpen)
        .onChange(of: lead, initial: true) { if let lead { (isBuilt, isOpen, project) = (true, true, lead) } }
        .task(id: isShown) {
            guard isShown, !isBuilt else { return }
            try? await Task.sleep(for: .milliseconds(430))
            if !Task.isCancelled { isBuilt = true }
        }
    }

    private var more: some View {
        Button {
            isBuilt = true
            withAnimation(isCalm ? nil : .timingCurve(0.28, 0.07, 0.2, 1, duration: isOpen ? 0.31 : 0.38)) { isOpen.toggle() }
        } label: {
            HStack(spacing: Space.medium) {
                Glyph(.grid, 17, .medium).frame(width: 22)
                Text(say("더 보기")).type(.value, .medium)
                Glyph(.down, 13, .medium).foregroundStyle(Tone.faint).rotationEffect(.degrees(isOpen ? 180 : 0))
                Spacer(minLength: 0)
            }
            .foregroundStyle(Tone.strong)
            .frame(minHeight: Extent.row)
            .contentShape(Rectangle())
        }
        .buttonStyle(.plain)
        .accessibilityValue(isOpen ? say("펼침") : say("접힘"))
    }
}

/// 가끔 가는 자리, AI 의 사용량, 프로젝트마다의 스레드.
private struct DrawerMore: View {
    @Environment(Plop.self) private var plop
    @Environment(\.stand) private var stand
    @Environment(\.go) private var go

    var body: some View {
        let memos = plop.memos.counts
        DrawerRow(say("메모"), .memo, count: memos.fresh + (memos.out == nil ? 0 : 1)) { stand(.memos) }
        DrawerRow(say("만든 것"), .made, count: plop.work.outcomes.count { $0.isFresh && ($0.file != nil || $0.thumb != nil) }) { stand(.made) }
        DrawerRow(say("자동화"), .auto, count: broken) { stand(.auto(.last)) }.task { await plop.auto.addons.watch() }
        if let use = DrawerUse(plop.settings.usage) {
            DrawerUsage(use: use)
        } else {
            DrawerRow(say("사용량"), .usage) { go(.settings(.usage)) }
        }
        DrawerProjects()
    }

    /// 켜 두었는데 지난번에 안 된 기능(과 예약).
    private var broken: Int {
        (Novel.health.isIn ? plop.auto.bookings.count { $0.isOn && $0.health == .failed } : 0)
            + (plop.auto.addons.value ?? []).count { $0.isOn && ($0.error != nil || $0.last?.isGood == false) }
    }
}

/// 서랍의 큰 자리 한 줄.
struct DrawerRow: View {
    private let title: String
    private let icon: Icon
    private let count: Int
    private let press: () -> Void

    init(_ title: String, _ icon: Icon, count: Int = 0, press: @escaping () -> Void) {
        (self.title, self.icon, self.count, self.press) = (title, icon, count, press)
    }

    var body: some View {
        Button(action: press) {
            HStack(spacing: Space.medium) {
                Glyph(icon, 17, .medium).frame(width: 22)
                Text(title).type(.value, .medium)
                if count > 0 { Text("\(count)").type(.sub).foregroundStyle(Tone.faint) }
                Spacer(minLength: 0)
            }
            .foregroundStyle(Tone.strong)
            .frame(minHeight: Extent.row)
            .contentShape(Rectangle())
        }
        .buttonStyle(.plain)
        .accessibilityLabel(count > 0 ? "\(title), \(count)" : title)
    }
}
