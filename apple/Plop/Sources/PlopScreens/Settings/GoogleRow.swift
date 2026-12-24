import PlopData
import PlopDesign
import PlopStore
import SwiftUI
import UniformTypeIdentifiers

/// 메일을 보내고 Drive 에 올리는 Google 계정 한 줄. 바꾸는 것은 로그인한 Mac 에서만 된다.
struct GoogleRow: View {
    let account: GoogleBook.Account
    let place: Int
    let isOnly: Bool
    let isHere: Bool
    let change: (API.GoogleAct, String) -> Void
    let leave: () -> Void
    @Environment(\.go) private var go
    @State private var isRenaming = false
    @State private var name = ""

    var body: some View {
        AccountFace(
            title: account.label ?? account.mail ?? say("Google 계정 \(place)"), tag: account.isFirst && !isOnly ? say("기본") : nil, line: line, first: again,
            more: isHere ? more : []
        ) { GoogleDot() }
        .alert(say("별칭 바꾸기"), isPresented: $isRenaming) {
            TextField(say("예: 학교, 개인"), text: $name)
            Button(say("취소"), role: .cancel) {}
            Button(say("저장")) { change(.rename(account.id, String(name.prefix(20))), say("별칭을 바꿨어요.")) }
        }
    }

    private var line: String? {
        let uses = account.services.map { $0 == "mail" ? say("메일") : $0 == "drive" ? "Drive" : $0 }
        let words = [account.isStale ? say("다시 연결 필요") : nil, account.label == nil ? nil : account.mail].compactMap(\.self) + uses
        return words.isEmpty ? nil : words.joined(separator: " · ")
    }

    /// 끊긴 계정은 Mac 에서만 그 자리에서 다시 잇는다. 아이폰은 글로만 알린다.
    private var again: AccountAct? {
        guard Taste.isMac, isHere, account.isStale else { return nil }
        let services = account.services.isEmpty ? ["mail", "drive"] : account.services
        return AccountAct(title: say("다시 연결")) { go(.google(label: account.label ?? "", services: services)) }
    }

    private var more: [AccountAct] {
        (account.isFirst ? [] : [AccountAct(title: say("기본으로")) { change(.first(account.id), say("기본 계정을 바꿨어요.")) }]) + [
            AccountAct(title: say("별칭 바꾸기")) { (name, isRenaming) = (account.label ?? "", true) },
            AccountAct(title: say("연결 해제"), isDanger: true, run: leave),
        ]
    }
}

extension Place {
    /// Google 로그인을 기다리는 쪽. Mac 에만 있다.
    static func google(label: String, services: [String]) -> Place { .settings(.ai, at: "/google/\(services.joined(separator: ","))/\(label)") }
}

/// 이은 Google 계정이 하나도 없을 때.
struct GoogleNone: View {
    var body: some View {
        VStack(alignment: .leading, spacing: 3) {
            Text(say("연결된 Google 계정이 없어요")).type(.value, .medium).foregroundStyle(Tone.strong)
            Text(say("계정 추가에서 Google 을 골라 이어요.")).type(.sub).foregroundStyle(Tone.faint)
        }
        .padding(.vertical, 6)
        .frame(maxWidth: .infinity, minHeight: 60, alignment: .leading)
        .padding(.horizontal, Space.row)
    }
}

/// Google 계정을 더하는 쪽. 로그인은 Mac 의 브라우저에서만 이어진다.
struct AddGoogle: View {
    @Environment(Plop.self) private var plop
    @Environment(\.go) private var go
    @State private var name = ""
    @State private var sendsMail = true
    @State private var usesDrive = true
    @State private var isPicking = false
    @State private var problem: String?

    var body: some View {
        AccountPaper(say("Google 계정 추가")) {
            PaperGroup(say("별칭")) { AccountSlot(hint: say("예: 학교, 개인"), text: $name) {} }
            PaperGroup(say("쓸 기능")) {
                use(say("Gmail 보내기"), say("받은편지함은 읽지 않아요"), $sendsMail, other: usesDrive)
                use(say("Drive에 올리기"), say("새 파일로만 저장해요"), $usesDrive, other: sendsMail)
            }
            Text(problem ?? guide).type(.sub).foregroundStyle(Tone.faint).fixedSize(horizontal: false, vertical: true).paperSide().padding(.top, 10)
            if isNew {
                GlassButton(say("파일 고르기")) { isPicking = true }.paperSide().padding(.top, 16)
            } else {
                AccountButton(Taste.isMac ? say("Google에서 계속") : say("Mac 에서 더할 수 있어요"), isOff: !Taste.isMac, action: next).paperSide().padding(.top, 16)
            }
        }
        .onChange(of: name) { if name.count > 20 { name = String(name.prefix(20)) } }
        .task { await plop.settings.accounts.watch() }
        .fileImporter(isPresented: $isPicking, allowedContentTypes: [.json]) { result in
            if case .success(let file) = result { register(file) }
        }
    }

    /// 하나는 켜져 있어야 한다.
    private func use(_ title: String, _ about: String, _ on: Binding<Bool>, other: Bool) -> some View {
        Toggle(isOn: on) {
            VStack(alignment: .leading, spacing: 2) {
                Text(title).type(.value).foregroundStyle(Tone.strong)
                Text(about).type(.sub).foregroundStyle(Tone.faint)
            }
            // 이것이 없으면 Mac 에서 네모만 눌리고 글과 빈 곳은 눌리지 않는다
            .frame(maxWidth: .infinity, alignment: .leading)
            .contentShape(Rectangle())
        }
        .tint(Tone.strong)
        .disabled(on.wrappedValue && !other)
        .padding(.vertical, 6)
        .frame(maxWidth: .infinity, minHeight: 60, alignment: .leading)
        .padding(.horizontal, Space.row)
        .rowLine(from: Space.row, height: 0.5)
    }

    /// 로그인에 쓸 앱을 아직 등록하지 않은 Mac.
    private var isNew: Bool { Taste.isMac && plop.settings.accounts.value?.google?.isReady == false }

    private var guide: String {
        if !Taste.isMac { return say("Google 로그인은 Mac 의 브라우저에서만 이어져요.") }
        return isNew ? say("Google Cloud 에서 받은 데스크톱 앱의 파일(JSON)을 한 번 골라 주세요") : say("브라우저에서 Google 로그인을 마치면 목록에 나와요.")
    }

    private func next() { go(.google(label: name, services: (sendsMail ? ["mail"] : []) + (usesDrive ? ["drive"] : []))) }

    private func register(_ file: URL) {
        let isOpen = file.startAccessingSecurityScopedResource()
        defer { if isOpen { file.stopAccessingSecurityScopedResource() } }
        guard let data = try? Data(contentsOf: file), let json = JSON(reading: data) else { return problem = say("이 파일을 읽지 못했어요") }
        Task { problem = await plop.google(.register(json)) }
    }
}
