import PlopData
import PlopDesign
import PlopStore
import SwiftUI

/// 이 일이 고친 가지와 커밋. 알아야 할 때만 보는 화면이라 "더 보기" 안에서 온다.
struct BranchView: View {
    let job: Int
    @Environment(Plop.self) private var plop

    var body: some View {
        let page = plop.work.page(job: job)
        Leaf(say("가지와 기록"), kicker: page.value?.job.title, width: Extent.reading) {
            Loaded(plop.work.commits(job: job)) { sites in
                if sites.isEmpty {
                    Blank(say("따로 낸 가지가 없어요"), .history, sub: say("이 일은 폴더에서 바로 했어요"))
                } else {
                    Column(width: Extent.reading, gap: Space.wide) { ForEach(sites) { BranchPart(job: job, site: $0, isOnly: sites.count == 1) } }
                }
            }
        }
        .watching(page)
    }
}

private struct BranchPart: View {
    let job: Int
    let site: Commits
    let isOnly: Bool
    @Environment(Plop.self) private var plop
    @State private var name: String?

    var body: some View {
        VStack(alignment: .leading, spacing: Space.large) {
            if !isOnly { SectionHead(site.site) }
            Rows {
                if let now = name { editor(now) } else { branch }
                if site.bases.count > 1, let base = site.base {
                    ValueRow(say("합칠 가지"), Binding { base } set: { plop.rebase(job: job, on: $0) }, choices(base))
                } else if let base = site.base {
                    Row(say("합칠 가지"), note: base) { EmptyView() } tail: { EmptyView() }
                }
            }
            if site.commits.isEmpty { Hint(say("아직 커밋이 없어요")) } else { list }
        }
    }

    private var branch: some View {
        Row(say("가지"), sub: site.branch) {
            EmptyView()
        } tail: {
            if site.isOpen { WordButton(say("이름 바꾸기"), step: .sub) { name = site.branch ?? "" } }
        }
    }

    private func editor(_ now: String) -> some View {
        HStack(spacing: Space.medium) {
            Field(Binding { now } set: { name = $0 }, say("가지 이름"), focus: .constant(true), done: rename)
            WordButton(say("취소"), step: .sub) { name = nil }
            GlassButton(say("바꾸기"), nil, .main, size: .small, action: rename)
        }
        .padding(.horizontal, 12)
        .padding(.vertical, 6)
    }

    private var list: some View {
        VStack(alignment: .leading, spacing: 0) {
            SectionHead(say("커밋"), count: site.commits.count)
            Rows {
                ForEach(site.commits) { commit in
                    Row(commit.title, sub: commit.who, note: commit.at?.formatted(.dateTime.month().day().hour().minute())) { EmptyView() } tail: { EmptyView() }
                }
            }
        }
    }

    private func choices(_ base: String) -> [Choice<String>] { (site.bases.contains(base) ? site.bases : [base] + site.bases).map { Choice($0, $0) } }

    private func rename() {
        let new = (name ?? "").trimmingCharacters(in: .whitespaces)
        if !new.isEmpty, new != site.branch { plop.rename(job: job, branch: new) }
        name = nil
    }
}
