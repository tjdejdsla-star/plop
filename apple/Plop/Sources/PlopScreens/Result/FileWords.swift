import Foundation
import PlopData
import PlopDesign
import PlopText
import SwiftUI

/// 파일을 글로 읽은 것.
nonisolated enum FileWords: Sendable {
    /// 꾸며서 읽는 글과 표.
    case writing(Writing)
    /// 코드와 기록. 꾸미지 않고 고정폭으로. 길면 한 번에 다 그리지 않게 토막 낸다.
    case raw([String])
    /// 글이 아닌 것(묶음 파일).
    case none

    @concurrent static func open(_ bytes: Data, name: String?) async -> FileWords {
        // 묶음 파일을 통째로 글로 읽으면 화면이 멈춘다. 앞쪽에 빈 바이트가 있으면 글이 아니다
        if bytes.prefix(8192).contains(0) { return .none }
        let ending = name?.split(separator: ".").dropFirst().last?.lowercased() ?? ""
        guard bytes.first != UInt8(ascii: "{") || ending == "json" || JSON(reading: bytes)?["blocks"].isNull ?? true else {
            return .writing(await Writing.open(bytes))
        }
        if ["", "md", "markdown", "txt", "csv", "tsv"].contains(ending) || ending.contains(where: { !$0.isASCII || $0.isNumber || $0 == " " }) {
            return .writing(await Writing.open(bytes))
        }
        return .raw(cut(bytes.prefix(2 << 20).words))
    }

    private static func cut(_ text: String) -> [String] {
        let lines = text.split(separator: "\n", omittingEmptySubsequences: false)
        return stride(from: 0, to: lines.count, by: 80).map { lines[$0..<min($0 + 80, lines.count)].joined(separator: "\n") }
    }
}

nonisolated extension Data {
    /// 글자로. 한글 엑셀이 만든 표는 옛 한글 부호(cp949)로 되어 있다.
    var words: String {
        if let text = String(data: self, encoding: .utf8) { return text }
        let old = CFStringConvertEncodingToNSStringEncoding(CFStringEncoding(CFStringEncodings.dosKorean.rawValue))
        return String(data: self, encoding: String.Encoding(rawValue: old)) ?? String(decoding: self, as: UTF8.self)
    }
}

/// 코드와 기록을 있는 그대로.
struct RawPage: View {
    let pieces: [String]

    var body: some View {
        ScrollView {
            LazyVStack(alignment: .leading, spacing: 5) {
                ForEach(pieces.indices, id: \.self) { place in
                    Text(verbatim: pieces[place]).font(.system(size: 14, design: .monospaced)).lineSpacing(5).foregroundStyle(Tone.text)
                }
            }
            .textSelection(.enabled)
            .frame(maxWidth: .infinity, alignment: .leading)
            .padding(.horizontal, 22)
            .padding(.vertical, 24)
        }
        .livelyScroll()
    }
}
