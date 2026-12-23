import PlopData
import PlopDesign
import PlopStore
import SwiftUI

/// 맡겨 둔 키. 값은 컴퓨터의 열쇠고리에만 있고, 여기에는 이름과 마지막 네 글자만 온다.
struct KeysPage: View {
    @Environment(Plop.self) private var plop

    var body: some View {
        SettingPage(say("키 보관소")) {
            GearLoaded(plop.gear.keys) { box in
                if box.isLocked { Hint(say("컴퓨터의 열쇠고리가 잠겨 있어요. 컴퓨터의 잠금을 풀면 다시 쓸 수 있어요."), .info) }
                if box.keys.isEmpty {
                    Blank(say("맡긴 키가 없어요"), .key, sub: say("날씨나 지도처럼 키가 필요한 서비스를 AI 가 쓰게 하려면 맡겨 두세요."))
                } else {
                    SettingGroup(say("맡긴 키"), hint: say("AI 에게는 키를 보여 주지 않아요. 정해 둔 곳으로 보낼 때만 plop 이 대신 붙여요.")) {
                        ForEach(box.keys) { KeyLine(key: $0, canWrite: box.canWrite) }
                    }
                }
                if box.canWrite {
                    NewKey(names: Set(box.keys.map { $0.name.lowercased() }))
                } else {
                    Hint(say("키를 맡기고 고치고 지우는 것은 컴퓨터의 plop 에서 해 주세요. 키가 폰을 지나가지 않게 하려는 거예요."))
                }
            }
        }
    }
}

// MARK: - 키 하나

private struct KeyLine: View {
    let key: Keybox.Key
    let canWrite: Bool
    @State private var isOpen = false
    @State private var isTesting = false
    /// 적은 것이 주소가 아니다.
    @State private var isOdd = false
    @Environment(Plop.self) private var plop
    @Environment(\.go) private var go

    var body: some View {
        VStack(spacing: 0) {
            LongRow(title, line, action: { withAnimation(Move.small) { isOpen.toggle() } }) {
                Glyph(.down, 11, .semibold).foregroundStyle(Tone.trace).rotationEffect(.degrees(isOpen ? 180 : 0))
            }
            .accessibilityHint(isOpen ? say("접기") : say("자세히 보기"))
            if isOpen {
                facts
                if canWrite { rules }
                loans
                acts
            }
        }
    }

    fileprivate static var odd: String { say("쓰는 곳은 api.example.com 처럼 주소로 적어 주세요") }

    private var title: String { key.tail.map { "\(key.name)  ···· \($0)" } ?? key.name }

    private var line: String {
        if let until = key.restsUntil { return say("잔액이 떨어져 \(Moment.next(until))까지 쉬어요") }
        return key.line ?? say("아직 쓴 적 없어요")
    }

    private var facts: some View {
        VStack(alignment: .leading, spacing: Space.small) {
            FactLine(say("이번 달"), key.limit > 0 ? say("\(key.limit)번 가운데 \(key.used)번") : say("\(key.used)번"))
            FactLine(say("토큰"), key.tokens > 0 ? key.tokens.formatted() : nil)
            FactLine(say("맡긴 날"), key.added.map { Moment.day($0) })
            FactLine(say("시험"), key.test)
            if !canWrite {
                FactLine(say("쓰는 곳"), key.hosts.isEmpty ? say("정하지 않았어요") : key.hosts.joined(separator: ", "))
                FactLine(say("물어보기"), key.ask.name)
            }
        }
        .padding(.horizontal, Space.card)
        .padding(.vertical, Space.small)
    }

    @ViewBuilder private var rules: some View {
        ValueRow(
            say("물어보기"), Binding { key.ask } set: { plop.set(key: key.name, .ask($0)) }, Keybox.Ask.allCases.map { Choice($0, $0.name) },
            sub: say("일이 이 키를 쓰려고 할 때"))
        ValueRow(
            say("한 달 한도"), Binding { key.limit } set: { plop.set(key: key.name, .limit($0)) },
            limits.map { Choice($0, $0 == 0 ? say("끝없이") : say("\($0)번")) }, sub: say("넘으면 빌려주지 않아요"))
        ForEach(key.hosts, id: \.self) { host in
            Row(host, sub: say("쓰는 곳")) {} tail: {
                GlassButton(.close, say("\(host) 빼기"), size: .small) { plop.set(key: key.name, .hosts(key.hosts.filter { $0 != host })) }
            }
        }
        AddLine(key.hosts.isEmpty ? say("쓰는 곳 (api.example.com)") : say("쓰는 곳 더하기"), trying: { words in
            guard let host = Keybox.host(words) else {
                isOdd = true
                return false
            }
            isOdd = false
            if !key.hosts.contains(host) { plop.set(key: key.name, .hosts(key.hosts + [host])) }
            return true
        })
        if isOdd { Hint(Self.odd, .info).padding(.horizontal, Space.card).padding(.bottom, Space.medium) }
    }

    /// 고를 수 있는 한도. 다른 데서 정한 값도 그대로 보인다.
    private var limits: [Int] { Set([0, 50, 100, 300, 1000, 3000, key.limit]).sorted() }

    private var loans: some View {
        ForEach(key.loans) { loan in
            Row(loan.title, sub: loan.last.map { "\(Moment.ago($0)) · \(say("\(loan.count)번"))" }, opens: true, action: { go(.job(loan.id)) })
        }
    }

    private var acts: some View {
        HStack(spacing: Space.small) {
            if isTesting { PlopDesign.Mark.running }
            Spacer(minLength: 0)
            GlassButton(say("시험해 보기"), size: .small) {
                isTesting = true
                Task {
                    _ = await plop.test(key: key.name)
                    isTesting = false
                }
            }
            .disabled(isTesting)
            if canWrite { GlassButton(say("지우기"), .trash, size: .small) { plop.remove(key: key.name) } }
        }
        .padding(.horizontal, Space.card)
        .padding(.vertical, Space.medium)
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
            problem = KeyLine.odd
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
