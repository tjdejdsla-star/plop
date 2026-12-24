import Foundation

extension String {
    /// 이 말 뒤에 올 조사. 받침이 있으면 `closed`, 없으면 `open`, ㄹ 받침이면 `rieul`. 조사가 없는 언어에서는 비어 있다.
    public func particle(_ closed: String, _ open: String, rieul: String? = nil) -> String {
        guard Call.language == "ko" else { return "" }
        guard let last = unicodeScalars.last, (0xAC00...0xD7A3).contains(last.value) else { return open }
        return switch (last.value - 0xAC00) % 28 {
        case 0: open
        case 8: rieul ?? closed
        default: closed
        }
    }

    /// 조사까지 붙인 말. 영문과 숫자 뒤에서는 한 칸 띄운다.
    public func josa(_ closed: String, _ open: String, rieul: String? = nil) -> String {
        let particle = particle(closed, open, rieul: rieul)
        guard !particle.isEmpty, let last = self.last, last.isASCII, last.isLetter || last.isNumber else { return self + particle }
        return self + " " + particle
    }
}
