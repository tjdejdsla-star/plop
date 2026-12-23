import Foundation
import PlopData
import PlopLink
import PlopStore
import UserNotifications

/// 잠긴 채로 온 알림을 폰 안에서 풀어 채운다. 중계와 애플은 내용을 볼 수 없다.
public nonisolated struct Envelope: Sendable {
    private let note: Sealed.Note

    public init(_ info: [AnyHashable: Any], with vault: any Vault = Keychain()) { note = Sealed.open(info, with: vault) }

    /// 글, 소리, 단추를 채운다. 못 풀었으면 내용 없는 바탕 글이 남는다.
    public func fill(_ content: UNMutableNotificationContent) {
        content.title = note.title
        content.body = note.body
        // 봉투 밖에 적힌 것은 누가 적었는지 모른다. 어디로 갈지는 봉투 안의 것만 믿는다
        content.userInfo = note.userInfo
        // 새 이름을 모르는 앱을 위해 옛 이름도 함께 온다. 아는 이름이면 새것이 먼저다
        let kinds = [note.data["category2"]?.text, note.category].compactMap(\.self)
        if let kind = kinds.first(where: { NoticeKind(rawValue: $0) != nil }) { content.categoryIdentifier = kind }
        content.sound = Self.sound(note.sound)
        // 중계가 묶음을 주지 않았으면 여기서 나눈다. 스레드가 있으면 스레드끼리 모인다
        if content.threadIdentifier.isEmpty { content.threadIdentifier = group }
        // 내 답을 기다리는 것이 여럿 가운데 먼저 보이게
        content.relevanceScore = content.categoryIdentifier.hasPrefix("HUB_ASK") ? 1 : 0.5
    }

    private var group: String {
        if let thread = note.data["threadID"]?.int { return "thread-\(thread)" }
        return (note.category ?? "plop").lowercased()
    }

    private static func sound(_ name: String?) -> UNNotificationSound? {
        switch name {
        case nil: nil
        case "default": .default
        case let name?: UNNotificationSound(named: UNNotificationSoundName(name))
        }
    }

    /// 결과 알림에 붙일 그림. 이어 둔 컴퓨터에 잠깐 물어본다.
    public func picture(in root: URL = .plop) async -> UNNotificationAttachment? {
        guard note.category == NoticeKind.done.rawValue, let job = note.data["jobID"]?.int, let hand = try? Errand(to: note.computer, in: root),
            let world = try? await within(.seconds(12), { try await hand.world() })
        else { return nil }
        let glance = Glance(world)
        // 온 김에 위젯이 볼 것도 새로 적는다
        if note.computer == nil || Errand.isShown(hand.computer.id, in: root) { Kept(glance).write(in: root) }
        guard let made = glance.makes.first(where: { $0.place?.lastPathComponent == "\(job)" }), let path = made.picture,
            let file = await Pictures(in: root).get(path, by: hand)
        else { return nil }
        // 붙인 파일은 iOS 가 가져가므로 베낀 것을 준다
        let copy = URL.temporaryDirectory.appending(path: "\(UUID().uuidString).jpg")
        guard (try? FileManager.default.copyItem(at: file, to: copy)) != nil else { return nil }
        return try? UNNotificationAttachment(identifier: "picture", url: copy)
    }
}
