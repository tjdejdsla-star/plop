import PlopData
import PlopDesign
import PlopStore
import SwiftUI

/// 맡겨 둔 키. 값은 컴퓨터의 열쇠고리에만 있고, 여기에는 이름과 마지막 네 글자만 온다.
struct KeysPage: View {
    @Environment(\.settingAt) private var at

    var body: some View {
        if let at, at.hasPrefix("/key/") { KeyPage(name: String(at.dropFirst(5))) } else { KeysHome() }
    }
}

private struct KeysHome: View {
    @Environment(Plop.self) private var plop

    var body: some View {
        SettingPage(Place.Setting.keys.title, lead: say("plop 의 일이 쓰는 API 키를 Mac 키체인에 맡겨 두고, 쓸 때만 잠깐 빌려줘요.")) {
            GearLoaded(plop.gear.keys) { box in
                let canWrite = box.canWrite && (isMac || Novel.folds.isIn)
                if box.isLocked { SettingHint(say("Mac 이 잠겨 키를 못 꺼내요. Mac 잠금을 풀면 다시 빌려줄 수 있어요.")) }
                if box.keys.isEmpty {
                    SettingGroup { Row(say("맡긴 키가 없어요"), sub: canWrite ? nil : say("키는 Mac 의 plop 화면에서 맡겨요")) }
                } else {
                    SettingGroup(
                        say("맡긴 키"), hint: canWrite ? say("키는 AI 에게 보이지 않아요. plop 이 대신 붙여요.") : say("키는 Mac 의 plop 화면에서 맡겨요. 값은 아이폰을 거치지 않아요."),
                        icons: true
                    ) {
                        ForEach(box.keys) { KeyRow(key: $0) }
                    }
                }
                if canWrite { SettingFold(holding: ["new"]) { NewKey(names: Set(box.keys.map { $0.name.lowercased() })) } }
            }
        }
    }
}

private struct KeyRow: View {
    let key: Keybox.Key
    @Environment(\.go) private var go

    var body: some View {
        Row(key.name, .key, sub: line, note: key.used > 0 ? say("\(key.used)번") : nil, opens: true, action: { go(.settings(.keys, at: "/key/\(key.name)")) })
    }

    private var line: String {
        let hosts = key.hosts.first.map { key.hosts.count > 1 ? say("\($0) 외 \(key.hosts.count - 1)곳") : $0 }
        // 쉬는 까닭이 먼저다. 어디에 쓰는지는 열면 있다
        return ["••••\(key.tail ?? "")", key.restsUntil != nil ? say("잔액이 없어 쉬는 중") : hosts].compactMap(\.self).joined(separator: " · ")
    }
}

/// 키 하나: 쓰는 곳, 물어보기, 이번 달 한도와 쓴 것, 최근 쓴 일.
private struct KeyPage: View {
    let name: String
    @Environment(Plop.self) private var plop
    @Environment(\.go) private var go
    @State private var isAsking = false
    @State private var isTesting = false

    var body: some View {
        let box = plop.gear.keys.value
        let key = box?.keys.first { $0.name == name }
        SettingPage(name, lead: key.map { "••••\($0.tail ?? "")" }) {
            if let key, let box {
                HostGroup(key: key, canWrite: box.canWrite)
                if box.canWrite { rules(key) } else { SettingGroup { Row(say("물어보기"), note: key.ask.name) } }
                SettingGroup(say("이번 달")) {
                    Row(say("쓴 횟수"), note: key.limit > 0 ? say("\(key.used)번 / \(key.limit)번") : say("\(key.used)번"))
                    if key.tokens > 0 { Row(say("토큰"), note: key.tokens.formatted()) }
                }
                if !key.loans.isEmpty { loans(key) }
                SettingGroup(hint: key.test) {
                    Row(say("시험해 보기"), action: { test(key) }) { EmptyView() } tail: { if isTesting { PlopDesign.Mark.running } }.disabled(isTesting)
                    if box.canWrite {
                        Row(say("이 키 지우기"), action: { isAsking = true })
                            .confirm($isAsking, say("이 키를 지울까요? Mac 키체인에서도 지워요."), yes: say("지우기")) {
                                plop.remove(key: key.name)
                                go(.settings(.keys))
                            }
                    }
                }
            } else if box != nil {
                SettingHint(say("이 키는 이제 없어요."))
            }
        }
        .task { await plop.gear.keys.watch() }
    }

    @ViewBuilder private func rules(_ key: Keybox.Key) -> some View {
        SettingHead(say("물어보기"))
        Chooser(Binding { key.ask } set: { plop.set(key: key.name, .ask($0)) }, Keybox.Ask.allCases.map { Choice($0, $0.name) }, wide: true)
        SettingGroup(say("이번 달 한도"), hint: say("다 쓰면 알릴게요.")) {
            ValueRow(
                say("쓸 수 있는 횟수"), Binding { key.limit } set: { plop.set(key: key.name, .limit($0)) },
                Set([0, 50, 100, 300, 1000, 3000, key.limit]).sorted().map { Choice($0, $0 == 0 ? say("없음") : say("\($0)번")) })
        }
    }

    private func loans(_ key: Keybox.Key) -> some View {
        SettingGroup(say("최근 쓴 일")) {
            ForEach(key.loans) { loan in
                Row(loan.title, sub: loan.last.map { "\(Moment.date($0)) \(Moment.clock($0))" }, note: say("\(loan.count)번"), action: { go(.job(loan.id)) })
            }
        }
    }

    private func test(_ key: Keybox.Key) {
        isTesting = true
        Task {
            _ = await plop.test(key: key.name)
            isTesting = false
        }
    }
}

private struct HostGroup: View {
    let key: Keybox.Key
    let canWrite: Bool
    /// 적은 것이 주소가 아니다.
    @State private var isOdd = false
    @Environment(Plop.self) private var plop

    fileprivate static var odd: String { say("쓰는 곳은 api.example.com 처럼 주소로 적어 주세요") }

    var body: some View {
        SettingGroup(say("쓰는 곳"), hint: isOdd ? Self.odd : nil) {
            if key.hosts.isEmpty, !canWrite { Row(say("정하지 않았어요")) }
            ForEach(key.hosts, id: \.self) { host in
                Row(host) { EmptyView() } tail: {
                    if canWrite {
                        GlassButton(.close, say("\(host) 빼기"), size: .small) { plop.set(key: key.name, .hosts(key.hosts.filter { $0 != host })) }
                    }
                }
            }
            if canWrite {
                AddLine(key.hosts.isEmpty ? say("쓰는 곳 (api.example.com)") : say("쓰는 곳 더하기"), trying: { words in
                    let host = Keybox.host(words)
                    isOdd = host == nil
                    guard let host else { return false }
                    if !key.hosts.contains(host) { plop.set(key: key.name, .hosts(key.hosts + [host])) }
                    return true
                })
            }
        }
    }
}

// MARK: - 새 키

private struct NewKey: View {
    let names: Set<String>
    @State private var name = ""
    @State private var value = ""
    @State private var host = ""
    @State private var problem: String?
    @Environment(Plop.self) private var plop

    var body: some View {
        SettingGroup(say("키 맡기기"), hint: say("키는 이 컴퓨터의 열쇠고리에만 넣어요. 맡긴 뒤에는 여기서도 다시 볼 수 없어요.")) {
            FormCard(problem, yes: isKnown ? say("새 값으로 바꾸기") : say("맡기기"), isReady: !named.isEmpty && !value.isEmpty, send: put) {
                Field($name, say("이름 (weather)"))
                Field($value, say("키 붙여 넣기"), .key, secret: true)
                Field($host, say("쓰는 곳 (api.example.com)"))
            }
        }
        .here("new")
        .onDisappear { value = "" }
    }

    private var named: String { name.trimmingCharacters(in: .whitespacesAndNewlines) }
    private var isKnown: Bool { names.contains(named.lowercased()) }

    private func put() async {
        let words = host.split { $0 == "," || $0.isWhitespace }.map(String.init)
        let hosts = words.compactMap(Keybox.host)
        guard hosts.count == words.count else {
            problem = HostGroup.odd
            return
        }
        problem = await plop.put(key: named, value: value.trimmingCharacters(in: .whitespacesAndNewlines), hosts: hosts)
        // 넣었으면 화면에 남겨 둘 까닭이 없다
        if problem == nil { (name, value, host) = ("", "", "") }
    }
}

nonisolated extension SettingItem {
    static var keys: [SettingItem] {
        [
            SettingItem(.keys, say("키 보관소"), say("열쇠 비밀번호 토큰 API 키 한도")),
            SettingItem(.keys, at: "new", say("키 맡기기"), say("키 더하기 넣기 바꾸기 API key")),
        ]
    }
}
