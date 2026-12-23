import PlopData
import PlopDesign
import PlopStore
import SwiftUI

/// PR 에 달린 말. 누가 어느 줄에 했는지와, 그 말대로 고치게 하는 단추와 답하는 단추가 있다.
struct Remarks: View {
    let job: Int
    let isOpen: Bool
    @Environment(Plop.self) private var plop
    @State private var writing = false

    var body: some View {
        let shelf = plop.work.remarks(job: job), all = shelf.value ?? []
        let heads = all.filter { one in one.parent == nil || !all.contains { $0.number == one.parent } }
        let left = heads.filter { $0.canTake && !$0.isTaken }
        VStack(alignment: .leading, spacing: Space.medium) {
            HStack {
                SectionHead(say("댓글"), count: all.count)
                if isOpen, left.count > 1 { WordButton(say("모두 반영하기"), step: .sub) { if Press.take() { plop.take(job: job, remarks: left) } } }
            }
            ForEach(heads) { head in
                RemarkCard(job: job, remark: head, replies: all.filter { $0.parent != nil && $0.parent == head.number }, isOpen: isOpen)
            }
            if shelf.value?.isEmpty == true { Hint(say("아직 댓글이 없어요")) } else if let fault = shelf.fault { Hint(fault.line) }
            if isOpen {
                if writing {
                    ReplyBox(hint: say("PR에 남길 말"), yes: say("댓글 달기"), close: { writing = false }) { plop.comment(job: job, $0) }
                } else {
                    WordButton(say("댓글 달기"), step: .sub) { writing = true }
                }
            }
        }
        .watching(shelf)
    }
}

private extension Remark {
    /// 고칠 거리가 있는 말인가. 좋다고만 한 검토는 아니다.
    var canTake: Bool { !text.isEmpty && verdict != "approved" }

    var head: String {
        switch verdict {
        case "approved": say("\(who) · 좋다고 했어요")
        case "changes_requested": say("\(who) · 고쳐 달라고 했어요")
        default: who
        }
    }
}

private struct RemarkCard: View {
    let job: Int
    let remark: Remark
    let replies: [Remark]
    let isOpen: Bool
    @Environment(Plop.self) private var plop
    @State private var replying = false

    var body: some View {
        Card {
            VStack(alignment: .leading, spacing: Space.small) {
                words(remark)
                if let path = remark.path { place(path) }
                ForEach(replies) { reply in
                    HStack(alignment: .top, spacing: Space.medium) {
                        Rectangle().fill(Tone.line).frame(width: 2)
                        words(reply)
                    }
                    .fixedSize(horizontal: false, vertical: true)
                }
                if replying {
                    ReplyBox(hint: say("\(remark.who)에게 답하기"), yes: say("답하기"), close: { replying = false }) { plop.comment(job: job, $0, on: remark) }
                } else if isOpen {
                    acts
                }
            }
            .frame(maxWidth: .infinity, alignment: .leading)
        }
    }

    private func words(_ one: Remark) -> some View {
        VStack(alignment: .leading, spacing: 2) {
            HStack(alignment: .firstTextBaseline, spacing: Space.small) {
                Text(one.head).type(.sub, .medium).foregroundStyle(Tone.text)
                if let at = one.at { Text(at.formatted(.dateTime.month().day().hour().minute())).type(.tag).foregroundStyle(Tone.faint) }
            }
            if !one.text.isEmpty { Text(verbatim: one.text).type(.row).foregroundStyle(Tone.strong).textSelection(.enabled) }
        }
        .frame(maxWidth: .infinity, alignment: .leading)
    }

    private func place(_ path: String) -> some View {
        VStack(alignment: .leading, spacing: 6) {
            Text(remark.line.map { say("\(name(path)) \($0)번째 줄") } ?? name(path)).type(.tag).foregroundStyle(Tone.faint)
            if let hunk = remark.hunk { CodeLines(hunk.split(separator: "\n").dropFirst().suffix(4).map(String.init)) }
        }
        .padding(10)
        .frame(maxWidth: .infinity, alignment: .leading)
        .background(Tone.fill, in: RoundedRectangle(cornerRadius: Round.small, style: .continuous))
    }

    @ViewBuilder private var acts: some View {
        HStack(spacing: Space.large) {
            if remark.isTaken {
                Text(say("반영하게 했어요")).type(.sub).foregroundStyle(Tone.faint)
            } else if remark.canTake {
                WordButton(say("반영하기"), step: .sub) { if Press.take() { plop.take(job: job, remarks: [remark]) } }
            }
            // 줄에 단 말에만 이어서 답할 수 있다. 나머지는 아래에 댓글로 단다
            if remark.number != nil { WordButton(say("답하기"), step: .sub) { replying = true } }
        }
    }

    private func name(_ path: String) -> String { path.split(separator: "/").last.map(String.init) ?? path }
}

/// 짧은 답을 쓰는 칸. 보내면 GitHub 에 바로 보인다.
private struct ReplyBox: View {
    let hint: String
    let yes: String
    let close: () -> Void
    let send: (String) -> Void
    @State private var text = ""
    @State private var typing = false

    var body: some View {
        VStack(alignment: .leading, spacing: Space.small) {
            Editor($text, hint, lines: 2...8, step: .row, focus: $typing)
                .padding(10)
                .background(Tone.hover, in: RoundedRectangle(cornerRadius: Round.medium, style: .continuous))
            HStack(spacing: Space.large) {
                Hint(say("GitHub에 바로 보여요"))
                Spacer(minLength: 0)
                WordButton(say("취소"), step: .sub, action: close)
                GlassButton(yes, nil, .main, size: .small) {
                    if Press.take() { send(text.trimmingCharacters(in: .whitespacesAndNewlines)) }
                    close()
                }
                .disabled(text.allSatisfy(\.isWhitespace))
            }
        }
        .inSight()
        .onAppear { typing = true }
    }
}
