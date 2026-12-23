import Foundation
import PlopData
@testable import PlopScreens
import PlopStore
import Testing

/// 쉼표로 나눈 글은 표로, 쉼표가 든 말은 그대로.
struct CommasTests {
    @Test func 표는_표로() {
        let table = Commas.table("번호,내용물\n1,겨울 장식\n2,\"접시, 여섯 장\"\n")
        #expect(table == "| 번호 | 내용물 |\n| --- | --- |\n| 1 | 겨울 장식 |\n| 2 | 접시, 여섯 장 |")
    }

    @Test func 미리보기에서_잘린_끝_줄() {
        #expect(Commas.table("가,나,다\n1,2,3\n4,5")?.hasSuffix("| 4 | 5 |  |") == true)
    }

    @Test(arguments: ["빵, 우유, 잼\n둘, 셋, 넷", "제목\n본문", "한 줄,뿐", "가,나\n다,라,마\n바,사", ""])
    func 글은_그대로(_ text: String) {
        #expect(Commas.table(text) == nil)
    }
}

/// 작은 그림을 얻는 자리. 본체가 준 그림이 먼저이고, 없으면 만든 것에서 직접 뜬다.
struct PosterTests {
    private func show(_ json: JSON) throws -> Show { try #require(Show(json)) }

    @Test func 웹_화면은_준_그림_다음에_직접() throws {
        let page = try show(["kind": "page", "url": "/jobs/9/file", "thumb": "/done/9/thumb"])
        #expect(Poster.address(page, wide: true) == "/done/9/thumb web:640x224:/jobs/9/file")
        #expect(Poster.address(page, wide: false) == "/done/9/thumb web:600x448:/jobs/9/file")
    }

    @Test func 그림은_제_것부터() throws {
        #expect(Poster.address(try show(["kind": "image", "url": "/done/9/show/0", "thumb": "/done/9/thumb"]), wide: true) == "/done/9/show/0 /done/9/thumb")
    }

    @Test func 글과_파일은_그림이_없음() throws {
        #expect(Poster.address(try show(["kind": "doc", "url": "/done/9/doc"]), wide: true) == nil)
        #expect(Poster.address(try show(["kind": "file", "url": "/jobs/9/file"]), wide: true) == nil)
    }
}

/// 본체가 모을 때 붙인 일 번호는 사람에게 보이지 않는다.
struct PlainNameTests {
    @Test(arguments: [
        ("플롭-22-소식지.html", "소식지.html"), ("플롭-28-9월-지출.xlsx", "9월-지출.xlsx"), ("plop-3-a.png", "a.png"), ("플롭-안내.md", "플롭-안내.md"), ("플롭-7-.md", "플롭-7-.md"),
    ])
    func 이름(_ given: String, _ shown: String) {
        #expect(Made(["name": .string(given), "url": "/jobs/1/file"])?.name == shown)
        #expect(Show(["kind": "file", "name": .string(given), "url": "/jobs/1/file"])?.name == shown)
    }
}
