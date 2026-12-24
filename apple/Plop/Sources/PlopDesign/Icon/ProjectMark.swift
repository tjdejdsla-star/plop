import SwiftUI

/// 프로젝트의 그림. 이름에서 뜻이 보이는 것을 고른다.
/// `ProjectMark("가을 여행", 14)`
public struct ProjectMark: View {
    private let name: String
    private let size: CGFloat
    private let weight: Font.Weight
    @Environment(\.projectSymbols) private var own
    @Environment(\.dynamicTypeSize) private var textSize

    public init(_ name: String, _ size: CGFloat = Glyph.usual, _ weight: Font.Weight = .regular) {
        self.name = name
        self.size = size
        self.weight = weight
    }

    public var body: some View {
        Image(systemName: own[name] ?? ProjectSymbol.of(name))
            .symbolRenderingMode(.monochrome)
            .font(.system(size: size * TypeStep.head.factor(textSize), weight: weight))
            .accessibilityHidden(true)
    }
}

public extension EnvironmentValues {
    /// 프로젝트 이름마다 따로 정해 둔 그림. 여기에 없으면 이름의 낱말로 고른다.
    @Entry var projectSymbols: [String: String] = [:]
}

nonisolated enum ProjectSymbol {
    /// 위에 있는 것이 이긴다.
    private static let meanings: [(symbol: String, words: [String])] = [
        ("drop", ["플롭", "plop", "허브", "hub"]),
        ("pencil.line", ["기록"]),
        ("checklist", ["평가", "채점", "루브릭"]),
        ("cpu", ["에이전트", "agent", "자동", "봇", "bot"]),
        ("camera.macro", ["식물", "텃밭"]),
        ("paintbrush.pointed", ["화보", "일러스트", "그림", "디자인", "시안"]),
        ("graduationcap", ["학교", "교무", "수업", "학급", "학생", "교실"]),
        ("hammer", ["작업실", "공방", "도구", "작업"]),
        ("book.closed", ["임용", "공부", "책", "독서", "시험"]),
        ("textformat", ["글꼴", "폰트", "글씨", "타자"]),
        ("camera", ["사진", "카메라", "인스타", "insta"]),
        ("play.rectangle", ["영상", "유튜브", "youtube", "광고", "비디오"]),
        ("server.rack", ["서버", "server", "배포", "운영"]),
        ("app", ["앱", "app", "아이폰", "iphone", "맥", "mac", "노트"]),
        ("wonsign", ["돈", "가계", "예산", "세금", "통장"]),
        ("airplane", ["여행", "비행", "여정"]),
        ("music.note", ["음악", "소리", "노래", "사운드"]),
        ("figure.run", ["운동", "달리기", "헬스", "건강"]),
        ("envelope", ["메일", "편지", "통신문", "알림"]),
        ("house", ["집", "살림", "가족", "이사"]),
        ("calendar", ["일정", "달력", "캘린더", "시간표"]),
        ("magnifyingglass", ["연구", "조사", "분석", "리포트", "보고"]),
        ("bag", ["쇼핑", "구매", "주문"]),
    ]
    private static let others = ["square.stack.3d.up", "circle.hexagongrid", "cube", "seal", "shippingbox", "diamond", "triangle", "capsule"]

    static func of(_ name: String) -> String {
        let name = name.lowercased()
        if let found = meanings.first(where: { $0.words.contains(where: name.contains) }) { return found.symbol }
        // 뜻을 모르는 이름도 볼 때마다 같은 그림이어야 한다. 시스템의 해시는 켤 때마다 달라 쓰지 않는다
        let sum = name.unicodeScalars.reduce(0) { ($0 * 31 + Int($1.value)) & 0xFFFF }
        return others[sum % others.count]
    }
}
