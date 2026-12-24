import AppIntents
import PlopGlance

/// 한 줄 맡기기. 앱은 열리지 않는다. 잠긴 폰을 든 다른 사람이 일을 시키지 못하게 잠금을 풀어야 된다.
struct HandOver: AppIntent {
    static let title: LocalizedStringResource = "plop 에 보내기"
    static let description = IntentDescription("쓰거나 말한 내용을 plop 으로 보내요. 앱을 열지 않아도 돼요.")
    static let authenticationPolicy = IntentAuthenticationPolicy.requiresAuthentication
    static var parameterSummary: some ParameterSummary { Summary("plop 에 \(\.$text) 보내기") }

    @Parameter(title: "내용", inputOptions: String.IntentInputOptions(multiline: true), requestValueDialog: "무엇을 보낼까요?") var text: String

    func perform() async throws -> some IntentResult & ReturnsValue<String> & ProvidesDialog {
        let words = await Spoken.hand(text)
        return .result(value: words, dialog: "\(words)")
    }
}

/// 묻거나 시키지 않고 메모에 담기.
struct KeepMemo: AppIntent {
    static let title: LocalizedStringResource = "메모에 담기"
    static let description = IntentDescription("글이나 주소를 plop 의 메모에 담아요. 앱은 열리지 않아요.")
    static let authenticationPolicy = IntentAuthenticationPolicy.requiresAuthentication
    static var parameterSummary: some ParameterSummary { Summary("메모에 \(\.$text) 담기") }

    @Parameter(title: "담을 말", requestValueDialog: "무엇을 담을까요?") var text: String

    func perform() async throws -> some IntentResult & ReturnsValue<String> & ProvidesDialog {
        let words = await Spoken.keep(text)
        return .result(value: words, dialog: "\(words)")
    }
}

/// 내 차례가 몇 개이고 무엇인지 묻기.
struct AskTurns: AppIntent {
    static let title: LocalizedStringResource = "내 차례 묻기"
    static let description = IntentDescription("답을 기다리는 것이 몇 개이고 무엇인지 말해 줘요.")
    static let authenticationPolicy = IntentAuthenticationPolicy.requiresAuthentication

    func perform() async throws -> some IntentResult & ReturnsValue<String> & ProvidesDialog {
        let words = await Spoken.turns()
        return .result(value: words, dialog: "\(words)")
    }
}
