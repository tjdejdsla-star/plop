import Testing
@testable import PlopScreens

@Suite struct PicksTests {
    @Test(arguments: [
        ("/", "/"), ("/요약", "/요약"), ("이거 @여", "@여"), ("@", "@"),
    ])
    func a_word_being_written_is_found(text: String, word: String) {
        #expect(Picks.word(in: text).map(String.init) == word)
    }

    @Test(arguments: ["", "그냥 글", "메일 a@b.com 으로", "@여행 ", "앞에 /요약", "/첫째\n둘째", "@여행 다음 말"])
    func plain_words_open_nothing(text: String) {
        #expect(Picks.word(in: text) == nil)
    }
}
