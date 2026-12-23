import Testing
@testable import PlopData

@Test func a_missing_field_is_just_empty() {
    let job: JSON = ["id": "12", "title": "", "steps": [["t": "읽기"]]]
    #expect(job["id"].int == 12)
    #expect(job["title"].text == nil)
    #expect(job["steps"][0]["t"].text == "읽기")
    #expect(job["steps"][3]["t"].text == nil)
}
