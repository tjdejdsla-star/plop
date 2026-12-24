import Foundation
import PlopData

/// 결과를 밖으로 내보내기. 화면이 고르게 한 뒤에만 부른다.
extension Plop {
    /// 그 일의 결과를 며칠 동안 열리는 링크로 만든다. 안 되면 까닭을 말하고 nil.
    public func share(job: Int, days: Int) async -> Share? { await get(API.share(job: job, days: days)) }

    /// 그 일로 만들어 아직 열려 있는 링크.
    public func shares(of job: Int) async -> [Share] {
        let all = try? await wire.ask(API.shares)
        return (all ?? []).filter { $0.job == job && $0.isLive }
    }

    public func stop(_ share: Share) { act(API.stop(share: share.id), saying: say("링크를 닫았어요")) { _ in } }

    /// 앞의 결과를 한 묶음 더 가져온다. 못 가져오면 까닭을 말하고 거짓.
    public func turnBack() async -> Bool {
        guard work.hasOlder, let last = work.older.last ?? work.outcomes.last, let page = await get(API.outcomes(before: last.id)) else { return false }
        work.add(older: page)
        return true
    }

    /// 이 결과물이 나온 일. 그림을 넘겨 보거나 고칠 곳을 말할 때 쓴다.
    public func origin(of show: Show) -> Outcome? {
        if let same = (work.outcomes + work.older).first(where: { $0.shows.contains { $0.id == show.id } }) { return same }
        // 카드마다 같은 것을 다른 주소로 부르기도 한다. 주소에 든 일 번호로 찾는다
        return show.job.flatMap(work.outcome)
    }

    /// 다른 앱에 건넬 파일. 받는 동안 기다린다. 안 되면 까닭을 말하고 nil.
    public func file(of show: Show) async -> URL? {
        guard let media = show.media ?? show.after else { return nil }
        do { return try await self.media.file(media, named: show.fileName) } catch {
            tell(Fault(error).fileLine, .fault)
            return nil
        }
    }
}

extension Show {
    /// 주소에 든 일 번호(`/jobs/3/file`, `/done/3/show/1`).
    public var job: Int? {
        let parts = (media ?? after ?? thumb)?.path.split(separator: "/", maxSplits: 3) ?? []
        return parts.count > 1 && ["jobs", "done"].contains(parts[0]) ? Int(parts[1]) : nil
    }

    /// 저장할 때의 이름. 이름이 없으면 어느 일의 것인지로 부른다.
    public var fileName: String {
        let base = name ?? job.map { "plop-\($0)" } ?? "plop"
        let tail = base.split(separator: ".", omittingEmptySubsequences: false).dropFirst().last ?? ""
        let isEnding = (1...5).contains(tail.count) && tail.allSatisfy { $0.isASCII && ($0.isLetter || $0.isNumber) } && tail.contains(where: \.isLetter)
        guard !isEnding, let ending else { return base }
        return "\(base).\(ending)"
    }

    private var ending: String? {
        switch kind {
        case .page: "html"
        case .image, .pair: "png"
        case .video: "mp4"
        case .audio: "m4a"
        case .pdf: "pdf"
        case .doc: "md"
        case .file: nil
        }
    }
}
