import PlopDesign
import PlopScreens
import SwiftUI

/// "단축키와 상태": 자주 쓰는 글쇠와 표시의 뜻.
struct KeysSheet: View {
    let close: () -> Void

    var body: some View {
        SheetFrame(say("단축키와 상태"), close: close) {
            VStack(alignment: .leading, spacing: 10) {
                ForEach(Self.keys, id: \.0) { words, sign in
                    HStack {
                        Text(words)
                        Spacer()
                        Text(verbatim: sign).type(13, .medium).foregroundStyle(Tone.muted)
                    }
                    .frame(height: 26)
                    .accessibilityElement(children: .combine)
                }
                Divider()
                HStack(spacing: 12) {
                    ForEach(Self.marks, id: \.1) { mark, words in
                        HStack(spacing: 5) {
                            mark.frame(width: 14, height: 14)
                            Text(words)
                        }
                    }
                }
                .type(12.5)
            }
        }
    }

    private static var keys: [(String, String)] {
        [
            (say("찾기"), "⌘ K"), (say("새 스레드"), "⌘ N"), (say("뒤로 · 앞으로"), "⌘ [  ·  ⌘ ]"), (say("프로젝트 목록"), "⌃ ⌘ S"),
            (say("검토 창"), "⌘ \\"), (say("보내기"), "↩"), (say("줄 바꾸기"), "⇧ ↩"), (say("닫기"), "Esc"),
        ]
    }

    private static var marks: [(PlopDesign.Mark, String)] {
        [(.turn, say("내 차례")), (.running, say("하는 중")), (.fresh, say("새 결과")), (.waiting, say("기다림"))]
    }
}
