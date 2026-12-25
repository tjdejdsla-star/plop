import Foundation

/// 지금 쓰는 plop 의 화면에 없던 자리. 쓰는 사람이 전후 사진을 보고 고른 것만 보인다.
///
///     if Novel.again.isIn { Button(…) }
///
/// 넣기로 하면 이름과 그 `if` 를 지우고, 넣지 않기로 하면 그 안의 화면까지 지운다.
/// 찍을 때는 `-novel all` 이나 `-novel again,bar` 으로 미리 본다.
public nonisolated enum Novel: String, CaseIterable, Sendable {
    /// 멈춘 답 옆의 "다시 답하기".
    case again
    /// 찾기의 바로 가기와 다른 앱에서 하던 대화.
    case outside
    /// Mac: 메뉴 막대에서 보낸 말의 답을 그 창에서 받기.
    case bar
    /// 아이폰 프로젝트 목록에서 찾던 이름이나 빈 화면의 단추로 바로 만들기. Mac 은 만들 때 폴더나 저장소에 묶기.
    case maker
    /// Mac: 첫 실행의 "아이폰 잇기"와 "macOS 의 허용", 한 줄 창을 부르는 글쇠.
    case first
    /// 위젯과 잠금 화면에서 바로 답하기.
    case reply
    /// 아이콘을 길게 누르면 새 스레드, 내 차례, 찾기로 바로 가기.
    case touch
    /// 폰에서 보는 Mac 화면의 "더 보기"(글 붙여 넣기와 가져오기, 화질)와, 뜬 허용 창을 크게 여는 것.
    case screen
    /// 메모의 "찾아 온 것" 아래에 전에 담은 것을 접어 두기.
    case tips
    /// 아이폰의 메모 하나에 비슷한 메모, plop 이 읽은 줄거리, 까닭까지 보이기.
    case kin
    /// 예약 카드에 지난번에 안 된 것과 지금 하는 중인 것까지 보이기.
    case health
    /// 아이폰의 지켜보기에서 묻지 않고 맡길 곳을 손수 더하기. 지금은 물어 온 카드에서 허락할 때만 는다.
    case trust
    /// 아이폰: 붙인 기능 하나의 접힌 "더 보기"(지난번, 부르는 말, 쓰는 권한, 시키는 말).
    case addon
    /// 대화 기록과 만든 것의 끝에서 더 앞의 것까지 가져오기. 지금은 요즘 것만 보인다.
    case older
    /// 아이폰: 예약 카드를 누르면 그 예약이, 최근 신호를 누르면 그 스레드가 열리기. 지금은 눌러도 아무 일이 없다.
    case tile
    /// 권한 기록에서 막힌 것을 이번만 지나가게 하기.
    case pass
    /// Mac: 사용량에 모델마다의 한도까지 보이기(아이폰에는 보인다).
    case models
    /// 아이폰의 잇는 첫 장: "Mac 앱 받기"의 주소를 AirDrop 이나 메시지로 컴퓨터에 보내기.
    case send
    /// Mac: 살펴보기 칸의 바뀐 것에서 파일마다의 "…"(이 파일만 되돌리기, 이름 복사)과 온 화면으로 "모두 보기".
    /// 두 앱: 결과 카드의 줄에서 "PR 보기"와 "겹친 자리"를 바로 열기.
    case review
    /// Mac: 살펴보기 칸에서 보고 있는 스레드의 결과를 온전한 화면으로 열기, 결과의 "…".
    case foot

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
