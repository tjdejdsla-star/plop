import Foundation

/// 지금 쓰는 plop 의 화면에 없던 자리. 쓰는 사람이 전후 사진을 보고 고른 것만 보인다.
///
///     if Novel.archive.isIn { FindBar(…) }
///
/// 넣기로 하면 이름과 그 `if` 를 지우고, 넣지 않기로 하면 그 안의 화면까지 지운다.
/// 찍을 때는 `-novel all` 이나 `-novel drawer,job` 으로 미리 본다.
public nonisolated enum Novel: String, CaseIterable, Sendable {
    /// 서랍의 더 보기에 내 차례와 도움말.
    case drawer
    /// 자동화, 만든 것, 찾기의 오른쪽 위 "…". Mac 에서는 왼쪽 목록의 머리.
    case dots
    /// 설정 쪽 맨 아래의 접힌 "더 보기".
    case folds
    /// 뒤로 단추에 진짜 앞 화면의 이름.
    case back
    /// 대화 기록의 찾기와 새로 시작하기.
    case record
    /// 일 화면의 기록 한 줄, 단계마다 AI 바꾸기, 멈춘 답의 다시 답하기.
    case job
    /// 내 차례의 카드 아래에 새 결과와 나중에 보기.
    case turns
    /// 보관한 스레드의 찾기와 지우기.
    case archive
    /// 찾은 것에 바로 가기와 맡기기. 다섯 줄까지만 보이고 나머지는 더 보기.
    case finds
    /// Mac: 미리 보기 아래의 보내기와 "…", 예약의 더 정하기, 메모의 프로젝트, 메뉴 막대에서 보낸 말의 답.
    case desk
    /// 메뉴 안의 새 줄: 스레드·말풍선·메모·결과·방·프로젝트를 길게 누르거나 "…"을 눌렀을 때, 줄 밀기, 더하기의 더 보기.
    case menus
    /// Mac: 어느 앱에서나 글쇠로 부르는 한 줄 창.
    case quick

    private static let chosen: Set<Self> = []

    public var isIn: Bool {
        #if DEBUG
        Self.trial.contains(self) || Self.chosen.contains(self)
        #else
        Self.chosen.contains(self)
        #endif
    }

    #if DEBUG
    private static let trial: Set<Self> = {
        let words = (UserDefaults.standard.string(forKey: "novel") ?? "").split(separator: ",").map(String.init)
        return words == ["all"] ? Set(allCases) : Set(words.compactMap(Self.init))
    }()
    #endif
}
