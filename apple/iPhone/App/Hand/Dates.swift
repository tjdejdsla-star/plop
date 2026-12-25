import EventKit
import PlopData
import PlopScreens

/// 캘린더와 미리 알림.
struct Dates {
    private let store = EKEventStore()

    // MARK: 일정

    func events(_ wish: Wish) async throws -> Hand.Done {
        try await allowEvents()
        let calendar = Calendar.current
        let from = calendar.startOfDay(for: wish.date("from") ?? .now)
        let to = calendar.date(byAdding: .day, value: 1, to: calendar.startOfDay(for: wish.date("to") ?? from)) ?? from + 86400
        let found = store.events(matching: store.predicateForEvents(withStart: from, end: max(to, from + 3600), calendars: nil))
            .sorted { $0.startDate < $1.startDate }.prefix(200)
        let events = found.map { event -> JSON in
            [
                "id": .string(event.eventIdentifier ?? ""), "title": .string(event.title ?? ""), "start": event.startDate.stamp, "end": event.endDate.stamp,
                "all_day": .bool(event.isAllDay), "calendar": .string(event.calendar?.title ?? ""), "location": .string(event.location ?? ""),
            ]
        }
        return .init(events.isEmpty ? say("그때 일정이 없어요") : say("일정 \(events.count)개를 plop 에 알려 줬어요"), ["events": .array(events)])
    }

    func add(event wish: Wish) async throws -> Hand.Done {
        guard let title = wish["title"] else { throw Hand.Cannot(say("일정 이름이 없어요")) }
        guard let start = wish.date("start") else { throw Hand.Cannot(say("언제인지 알 수 없어요")) }
        try await allowEvents()
        let event = EKEvent(eventStore: store)
        event.title = title
        event.isAllDay = wish.args["all_day"].bool ?? !wish.isTimed("start")
        event.startDate = start
        event.endDate = wish.date("end") ?? (event.isAllDay ? start : start + 3600)
        event.location = wish["location"]
        event.notes = wish["notes"]
        event.calendar = named(wish["calendar"], for: .event) ?? store.defaultCalendarForNewEvents
        do { try store.save(event, span: .thisEvent, commit: true) } catch { throw Hand.Cannot(say("캘린더에 넣지 못했어요")) }
        let named = event.isAllDay ? title : "\(start.formatted(.dateTime.month().day().hour().minute())) \(title)"
        return .init(say("\(named), 캘린더에 넣었어요"), ["id": .string(event.eventIdentifier ?? ""), "calendar": .string(event.calendar?.title ?? "")])
    }

    // MARK: 미리 알림

    func reminders(_ wish: Wish) async throws -> Hand.Done {
        try await allowReminders()
        let lists = wish["list"].map { name in store.calendars(for: .reminder).filter { $0.title == name } } ?? []
        let hasDone = wish.args["include_done"].on
        let query = store.predicateForReminders(in: lists.isEmpty ? nil : lists)
        let items = await withCheckedContinuation { (done: CheckedContinuation<[JSON], Never>) in
            store.fetchReminders(matching: query) { @Sendable found in
                done.resume(returning: (found ?? []).filter { hasDone || !$0.isCompleted }.prefix(200).map(Self.json))
            }
        }
        return .init(items.isEmpty ? say("미리 알림이 없어요") : say("미리 알림 \(items.count)개를 plop 에 알려 줬어요"), ["items": .array(items)])
    }

    private nonisolated static func json(_ item: EKReminder) -> JSON {
        [
            "id": .string(item.calendarItemIdentifier), "title": .string(item.title ?? ""), "due": item.dueDateComponents?.date?.stamp ?? .string(""),
            "done": .bool(item.isCompleted), "list": .string(item.calendar?.title ?? ""),
        ]
    }

    func add(reminder wish: Wish) async throws -> Hand.Done {
        guard let title = wish["title"] else { throw Hand.Cannot(say("미리 알림 내용이 없어요")) }
        try await allowReminders()
        let item = EKReminder(eventStore: store)
        item.title = title
        item.notes = wish["notes"]
        if let due = wish.date("due") {
            let parts: Set<Calendar.Component> = wish.isTimed("due") ? [.year, .month, .day, .hour, .minute] : [.year, .month, .day]
            item.dueDateComponents = Calendar.current.dateComponents(parts, from: due)
            if wish.isTimed("due") { item.addAlarm(EKAlarm(absoluteDate: due)) }
        }
        item.calendar = named(wish["list"], for: .reminder) ?? store.defaultCalendarForNewReminders()
        do { try store.save(item, commit: true) } catch { throw Hand.Cannot(say("미리 알림에 넣지 못했어요")) }
        return .init(say("\(title), 미리 알림에 넣었어요"), ["id": .string(item.calendarItemIdentifier)])
    }

    func finish(reminder wish: Wish) async throws -> Hand.Done {
        try await allowReminders()
        guard let item = wish["id"].flatMap({ store.calendarItem(withIdentifier: $0) }) as? EKReminder else { throw Hand.Cannot(say("그 미리 알림을 찾지 못했어요")) }
        item.isCompleted = true
        do { try store.save(item, commit: true) } catch { throw Hand.Cannot(say("끝냄으로 바꾸지 못했어요")) }
        return .init(say("\(item.title ?? say("미리 알림")), 끝냈어요"))
    }

    // MARK: 허용과 목록

    private func allowEvents() async throws {
        guard (try? await store.requestFullAccessToEvents()) == true else { throw Hand.Cannot.denied(say("캘린더")) }
    }

    private func allowReminders() async throws {
        guard (try? await store.requestFullAccessToReminders()) == true else { throw Hand.Cannot.denied(say("미리 알림")) }
    }

    private func named(_ name: String?, for kind: EKEntityType) -> EKCalendar? {
        name.flatMap { name in store.calendars(for: kind).first { $0.title == name && $0.allowsContentModifications } }
    }
}
