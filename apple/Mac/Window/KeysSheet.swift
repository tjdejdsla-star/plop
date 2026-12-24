import PlopDesign
import PlopScreens
import SwiftUI

/// "단축키와 상태": 자주 쓰는 글쇠, 표시의 뜻, 도움말로 가는 길.
struct KeysSheet: View {
    let close: () -> Void
    @Environment(\.go) private var go

    var body: some View {
        VStack(spacing: 0) {
            HStack {
                Text(say("단축키와 상태")).type(17, .semibold).foregroundStyle(Tone.strong).accessibilityAddTraits(.isHeader)
                Spacer(minLength: Space.small)
                DeskButton(.close, say("닫기"), size: 12, action: close)
            }
            .padding(.horizontal, 20)
            .deskHead(57)
            VStack(alignment: .leading, spacing: 0) {
                ForEach(Self.keys, id: \.0) { line($0.0, $0.1) }
                Rectangle().fill(Tone.line).frame(height: 1).padding(.vertical, 12)
                ForEach(Self.marks, id: \.1) { mark, words in
                    HStack(spacing: 10) {
                        mark.frame(width: 16)
                        Text(words).foregroundStyle(Tone.text)
                    }
                    .frame(height: 30)
                }
                Button(say("단축키 모두와 도움말")) { go(.help) }
                    .buttonStyle(DeskStyle())
                    .padding(.top, 10)
            }
            .type(14)
            .frame(maxWidth: .infinity, alignment: .leading)
            .padding(.horizontal, 24)
            .padding(.vertical, 15)
        }
    }

    private func line(_ words: String, _ sign: String) -> some View {
        HStack {
            Text(words).foregroundStyle(Tone.text)
            Spacer(minLength: Space.medium)
            Text(sign).type(13).foregroundStyle(Tone.muted)
        }
        .frame(height: 33)
    }

    private static var keys: [(String, String)] {
        [
            (say("찾기"), "⌘ K"), (say("새 스레드"), "⌘ N"), (say("뒤로 · 앞으로"), "⌘ [  ·  ⌘ ]"), (say("프로젝트 목록"), "⌃ ⌘ S"),
            (say("검토 창"), "⌘ \\"), (say("보내기"), "↩"), (say("줄 바꾸기"), "⇧ ↩"), (say("닫기"), "Esc"),
        ]
    }

    private static var marks: [(Mark, String)] {
        [(.turn, say("내 차례")), (.running, say("하는 중")), (.fresh, say("새 결과")), (.waiting, say("기다림"))]
    }
}
