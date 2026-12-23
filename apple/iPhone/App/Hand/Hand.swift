import PlopData
import PlopScreens
import PlopStore
import SwiftUI

/// 카드의 단추를 눌렀을 때 이 폰이 직접 하는 일. 사람이 누를 때만 하고, 결과를 본체에 알린다.
struct Hand {
    /// 한 일의 결과: 본체에 줄 것과 화면에 보일 한 줄.
    struct Done {
        var data: JSON
        var say: String

        init(_ say: String, _ data: JSON = [:]) { (self.data, self.say) = (data, say) }
    }

    /// 하지 못한 까닭. 화면에 그대로 보인다.
    struct Cannot: Error {
        var say: String

        init(_ say: String) { self.say = say }

        static func denied(_ what: String) -> Cannot { Cannot(PlopScreens.say("plop 의 \(what) 허용이 꺼져 있어요. 설정 › 앱 › plop 에서 켤 수 있어요")) }
    }

    let plop: Plop

    func run(_ move: Need.Act.Move, _ turn: Turn) async -> String? {
        guard case .phone(let op, let args, _) = move else { return nil }
        do {
            let done = try await work(op, Wish(args))
            plop.finish(turn, op: op, data: done.data, did: done.say)
            return nil
        } catch {
            let why = (error as? Cannot)?.say ?? say("하지 못했어요. 다시 눌러 주세요")
            plop.fail(turn, op: op, why: why)
            return why
        }
    }

    private func work(_ op: String, _ wish: Wish) async throws -> Done {
        switch op {
        case "calendar.read": try await Dates().events(wish)
        case "calendar.add": try await Dates().add(event: wish)
        case "reminders.read": try await Dates().reminders(wish)
        case "reminders.add": try await Dates().add(reminder: wish)
        case "reminders.done": try await Dates().finish(reminder: wish)
        case "contacts.find": try await People.find(wish)
        case "photos.find": try await Pictures.find(wish)
        case "photos.album": try await Pictures.gather(wish)
        case "photos.delete": try await Pictures.delete(wish)
        case "message.compose": try await Letter().message(wish)
        case "mail.compose": try await Letter().mail(wish)
        case "shortcut.run": try await Letter.shortcut(wish)
        default: throw Cannot(say("이 판의 plop 이 아직 모르는 일이에요. 앱을 업데이트해 주세요"))
        }
    }
}

/// 본체가 적어 보낸 부탁.
nonisolated struct Wish: Sendable {
    let args: JSON

    init(_ args: JSON) { self.args = args }

    subscript(name: String) -> String? { args[name].text?.trimmingCharacters(in: .whitespacesAndNewlines) }

    /// 하나만 글로 올 때도 있다.
    func list(_ name: String) -> [String] { args[name].texts.isEmpty ? [args[name].text].compactMap(\.self) : args[name].texts }

    /// 시각까지 적혀 있나. 날만 적힌 것은 하루 종일이다.
    func isTimed(_ name: String) -> Bool { (self[name]?.count ?? 0) > 10 }

    func date(_ name: String) -> Date? { self[name].flatMap(Self.date) }

    /// 시간대가 없으면 이 폰의 시각으로 읽는다.
    static func date(_ text: String) -> Date? {
        if let date = try? Date(text, strategy: .iso8601) { return date }
        if let date = try? Date(text, strategy: Date.ISO8601FormatStyle(includingFractionalSeconds: true)) { return date }
        let reader = DateFormatter()
        reader.locale = Locale(identifier: "en_US_POSIX")
        for shape in ["yyyy-MM-dd'T'HH:mm:ss", "yyyy-MM-dd'T'HH:mm", "yyyy-MM-dd HH:mm", "yyyy-MM-dd"] {
            reader.dateFormat = shape
            if let date = reader.date(from: text) { return date }
        }
        return nil
    }
}

nonisolated extension Date {
    /// 본체에 적어 줄 때의 꼴. 폰의 시간대를 함께 적는다.
    var stamp: JSON { .string(formatted(Date.ISO8601FormatStyle(timeZone: .current))) }
}
