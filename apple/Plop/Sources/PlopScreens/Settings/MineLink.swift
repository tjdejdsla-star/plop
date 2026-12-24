#if os(iOS)
import PlopDesign
import PlopStore
import SwiftUI

/// 이 폰이 이어진 컴퓨터. 끊기가 여기에 있고, 여러 대를 잇거나 이름을 바꾸는 것은 더 보기 안에 있다.
struct MineLink: View {
    @Environment(Links.self) private var links: Links?
    @Environment(Plop.self) private var plop
    @Environment(\.openURL) private var open
    @Environment(\.endTour) private var endTour
    @State private var isAsking = false
    @State private var problem: String?

    var body: some View {
        SettingPage(say("Mac 연결")) {
            VStack(alignment: .leading, spacing: 18) {
                if let endTour {
                    Text(say("예시 작업은 이 기기에서만 볼 수 있어요.")).type(.body).foregroundStyle(Tone.strong)
                    StartButton(say("둘러보기 종료")) { endTour() }
                } else {
                    HStack(spacing: Space.medium) {
                        MacMark(name: computer?.name ?? plop.name, family: computer?.family, width: 38)
                        Text(computer?.name ?? plop.name).type(.title).foregroundStyle(Tone.strong)
                    }
                    Text(say("Mac과 주고받는 내용은 암호화돼요. 연결을 끊으면 이 기기의 연결 키가 삭제돼요. Mac에서 시작한 작업은 계속돼요."))
                        .type(.body).foregroundStyle(Tone.strong).fixedSize(horizontal: false, vertical: true)
                }
                if let computer {
                    Button(say("연결 끊기"), role: .destructive) { isAsking = true }
                        .buttonStyle(DimStyle()).type(.body).foregroundStyle(Tone.danger)
                        .confirmationDialog(say("이 Mac과 연결을 끊을까요?"), isPresented: $isAsking) {
                            Button(say("연결 끊기"), role: .destructive) { cut(computer.id) }
                        }
                }
                if let problem { Hint(problem, .info) }
                Button(say("개인정보 처리방침")) { Feedback.home.map { open($0.appending(path: "privacy")) } }
                    .buttonStyle(DimStyle()).type(.sub).foregroundStyle(Tone.faint)
            }
            .padding(.horizontal, 4)
            .padding(.top, 24)
            if let links {
                SettingFold {
                    VStack(alignment: .leading, spacing: 0) { PairedList(links: links, inset: Space.row) }.padding(.top, SettingGap.plain)
                    if let computer { Naming(computer: computer, links: links).id(computer.id) }
                    AddComputer()
                }
            }
        }
    }

    private var computer: PlopStore.Computer? { links.flatMap { links in links.computers.all.first { $0.id == links.computers.chosen } } }

    private func cut(_ id: String) {
        Task { do { try await links?.unpair(id) } catch { problem = Pairer.say(error) } }
    }
}

private struct AddComputer: View {
    @Environment(\.go) private var go

    var body: some View { SettingGroup { Row(say("다른 컴퓨터 잇기"), .plus, action: { go(.pair) }) } }
}

/// 이 폰에서 부르는 이름. 컴퓨터의 이름은 그대로 둔다.
private struct Naming: View {
    let computer: PlopStore.Computer
    let links: Links
    @State private var name: String

    init(computer: PlopStore.Computer, links: Links) {
        self.computer = computer
        self.links = links
        _name = State(initialValue: computer.name)
    }

    var body: some View {
        SettingGroup(say("이 폰에서 부르는 이름")) {
            HStack(spacing: Space.small) {
                Field($name, computer.name, done: save)
                GlassButton(say("바꾸기"), size: .small, action: save).disabled(said.isEmpty || said == computer.name)
            }
            .padding(.vertical, 8)
        }
    }

    private var said: String { name.trimmingCharacters(in: .whitespacesAndNewlines) }
    private func save() { if !said.isEmpty { links.computers.rename(computer.id, said) } }
}
#endif
