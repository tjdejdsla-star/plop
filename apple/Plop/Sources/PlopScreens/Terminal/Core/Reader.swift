import Foundation

nonisolated extension Term {
    /// 셸이 보낸 글을 읽는다. 글자는 찍고, 표시(이스케이프)는 풀어서 화면에 시킨다.
    /// 표시가 두 번에 나뉘어 와도 이어서 읽는다.
    struct Reader: Sendable {
        private enum State { case words, escape, set(Int), hash, order, title, titleEnd, skip, skipEnd }

        private var state = State.words
        private var order = Order()
        private var title: [UInt8] = []

        mutating func read(_ text: String, into machine: inout Machine) {
            var text = text
            text.withUTF8 { read($0, into: &machine) }
        }

        private mutating func read(_ bytes: UnsafeBufferPointer<UInt8>, into machine: inout Machine) {
            var i = 0
            while i < bytes.count {
                if case .words = state {
                    let from = i
                    while i < bytes.count, bytes[i] >= 0x20, bytes[i] < 0x7F { i += 1 }
                    if i > from {
                        machine.put(bytes[from..<i])
                        continue
                    }
                    if bytes[i] >= 0x80 {
                        machine.put(Self.scalar(bytes, &i))
                        continue
                    }
                }
                step(bytes[i], &machine)
                i += 1
            }
        }

        /// 글은 언제나 온전한 UTF-8 로 온다.
        private static func scalar(_ bytes: UnsafeBufferPointer<UInt8>, _ i: inout Int) -> Unicode.Scalar {
            let first = bytes[i]
            let count = first >= 0xF0 ? 4 : first >= 0xE0 ? 3 : 2
            var code = UInt32(first) & (count == 4 ? 0x07 : count == 3 ? 0x0F : 0x1F)
            for k in 1..<count where i + k < bytes.count { code = code << 6 | UInt32(bytes[i + k] & 0x3F) }
            i += count
            return Unicode.Scalar(code) ?? "\u{FFFD}"
        }

        private mutating func step(_ byte: UInt8, _ machine: inout Machine) {
            switch state {
            case .title, .skip: gather(byte, &machine)
            case .titleEnd, .skipEnd: end(byte, &machine)
            default:
                switch byte {
                case 0x1B: state = .escape
                case 0x18, 0x1A: state = .words
                case 0..<0x20: machine.control(byte)
                case 0x7F: break
                default: take(byte, &machine)
                }
            }
        }

        private mutating func take(_ byte: UInt8, _ machine: inout Machine) {
            switch state {
            case .escape: escape(byte, &machine)
            case .set(let slot):
                machine.draws(slot, lines: byte == UInt8(ascii: "0"))
                state = .words
            case .hash:
                if byte == UInt8(ascii: "8") { machine.fillWithE() }
                state = .words
            case .order:
                if order.take(byte) {
                    state = .words
                    machine.obey(order)
                }
            default: break
            }
        }

        private mutating func escape(_ byte: UInt8, _ machine: inout Machine) {
            state = .words
            switch Character(Unicode.Scalar(byte)) {
            case "[":
                order = Order()
                state = .order
            case "]":
                title.removeAll(keepingCapacity: true)
                state = .title
            case "P", "X", "^", "_": state = .skip
            case "(": state = .set(0)
            case ")", "*", "+": state = .set(1)
            case "#": state = .hash
            case "7": machine.save()
            case "8": machine.restore()
            case "D": machine.down()
            case "E":
                machine.control(0x0D)
                machine.down()
            case "M": machine.up()
            case "H": machine.setTab()
            case "=": machine.modes.keypad = true
            case ">": machine.modes.keypad = false
            case "c": machine.reset()
            case "Z": machine.answer("\u{1B}[?62;22c")
            default: break
            }
        }

        // MARK: 창 이름, 링크, 색 묻기

        /// 끝나지 않은 표시 하나가 메모리를 다 쓰지 않게.
        private static let longest = 8192

        private mutating func gather(_ byte: UInt8, _ machine: inout Machine) {
            let isTitle = if case .title = state { true } else { false }
            switch byte {
            case 0x1B: state = isTitle ? .titleEnd : .skipEnd
            case 0x07:
                if isTitle { machine.tell(String(decoding: title, as: UTF8.self)) }
                state = .words
            case 0x18, 0x1A: state = .words
            default: if isTitle, title.count < Self.longest { title.append(byte) }
            }
        }

        /// ESC 뒤에 역슬래시가 오면 끝, 아니면 끊기고 새 표시가 시작된 것이다.
        private mutating func end(_ byte: UInt8, _ machine: inout Machine) {
            if case .titleEnd = state { machine.tell(String(decoding: title, as: UTF8.self)) }
            state = .words
            if byte != UInt8(ascii: "\\") { escape(byte, &machine) }
        }
    }

    /// `ESC [` 로 시작하는 시킴 하나: 앞의 표, 숫자들, 끝의 글자.
    struct Order: Sendable {
        private(set) var mark: UInt8 = 0
        private(set) var middle: UInt8 = 0
        private(set) var last: UInt8 = 0
        /// 적지 않은 자리는 -1.
        private(set) var numbers: [Int] = [-1]
        /// 앞의 것에 `:` 로 딸린 숫자들.
        private var tied: UInt64 = 0

        /// 끝까지 읽었으면 참.
        mutating func take(_ byte: UInt8) -> Bool {
            switch byte {
            case 0x30...0x39:
                let now = numbers[numbers.count - 1]
                numbers[numbers.count - 1] = min((now < 0 ? 0 : now) * 10 + Int(byte - 0x30), 65535)
            case UInt8(ascii: ";"), UInt8(ascii: ":"):
                guard numbers.count < 60 else { break }
                if byte == UInt8(ascii: ":") { tied |= 1 << UInt64(numbers.count) }
                numbers.append(-1)
            case 0x3C...0x3F: mark = byte
            case 0x20...0x2F: middle = byte
            default:
                last = byte
                return true
            }
            return false
        }

        func isTied(_ i: Int) -> Bool { i < 64 && tied & (1 << UInt64(i)) != 0 }

        /// 비었거나 0 이면 1 로 읽는 숫자(움직일 칸 수).
        func count(_ i: Int = 0) -> Int { max(1, value(i, 1)) }
        func value(_ i: Int, _ usual: Int = 0) -> Int { i < numbers.count && numbers[i] >= 0 ? numbers[i] : usual }
    }
}
