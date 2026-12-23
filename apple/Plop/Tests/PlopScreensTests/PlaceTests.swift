import Foundation
import PlopScreens
import Testing

@Test func every_place_with_an_address_opens_the_same_place_again() throws {
    let all: [Place] = [
        .home, .turns, .record, .bench, .thread(12), .thread(12, at: "talk:5"), .newThread(), .newThread(project: "여행 / 봄"), .job(3), .result(3),
        .changes(3), .projects, .room("동네 책방?"), .folder("글/초안", in: "여행"), .page("글/첫 쪽.md", in: "여행 & 사진"), .terminal("t-1"), .memos, .memo(9),
        .tips, .made(), .made(in: "가을 여행"), .addon("a1"), .auto(.signals), .booking(4), .booking(nil), .plan("a1"), .settings(nil), .settings(.notice), .settings(.permission, at: "kinds.send"), .trash, .archive, .search, .screen, .pair, .help,
    ]
    for place in all {
        let url = try #require(place.url, "\(place)")
        #expect(Place(url) == place)
    }
}

@Test func an_unknown_or_broken_address_opens_nothing() {
    for text in ["plop://", "plop://thread/x", "plop://nowhere", "plop://room/", "https://thread/3", "plop://page/a.md"] {
        #expect(URL(string: text).flatMap { Place($0) } == nil, "\(text)")
    }
}
