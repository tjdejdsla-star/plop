import Foundation

/// AI 가 일하며 남긴 기록의 한 줄. 본체가 `도구 · Bash ls` 처럼 적어 둔다.
public struct Trace: Identifiable, Hashable, Sendable {
    public enum Kind: Sendable { case start, said, command, tool, end }

    public let id: Int
    public let kind: Kind
    public let words: String

    /// `number` 는 몇 번째 줄인지.
    public init?(_ line: String, _ number: Int) {
        let line = line.trimmingCharacters(in: .whitespaces)
        guard !line.isEmpty else { return nil }
        id = number
        let parts = line.split(separator: " · ", maxSplits: 1).map(String.init)
        guard parts.count == 2 else {
            (kind, words) = (.said, line)
            return
        }
        switch parts[0] {
        case "시작": (kind, words) = (.start, parts[1])
        case "끝": (kind, words) = (.end, parts[1])
        case "도구":
            let tool = parts[1].split(separator: " ", maxSplits: 1).map(String.init)
            let isShell = Self.shells.contains(tool[0].lowercased())
            (kind, words) = isShell && tool.count == 2 ? (.command, tool[1]) : (.tool, parts[1])
        default: (kind, words) = (.said, parts[1])
        }
    }

    private static let shells: Set<String> = ["bash", "shell", "exec", "exec_command", "run_command", "run_shell_command", "command_execution", "local_shell"]
}
